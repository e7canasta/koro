use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use image::{DynamicImage, RgbaImage};
use mana_bus::payload::{DetectionMsg, PoseMsg, SegmentMsg};
use robo_body_parts::{
    BodyPartCropRect, BodyPartSegModel, BodyPartSegModelPaths, body_part_crop_from_bbox,
};
use robo_contracts::{Detection2D, DetectionId, ImagePoint, ImageRect, Keypoint2D};
use robo_inference_engine::{
    robo_detections_to_contract_detections, yolo_results_to_robo_detections,
};
use robo_scene_seg::{SceneSegModel, SceneSegModelPaths};
use robo_session::InferWorkerConfig;
use ultralytics_inference::logging::set_verbose;
use ultralytics_inference::{InferenceConfig as UltraConfig, YOLOModel};

use super::snapshot::{StreamFrame, StreamSignal, YoloSegPolygon};

const COCO_KEYPOINT_LABELS: [&str; 17] = [
    "nose",
    "left_eye",
    "right_eye",
    "left_ear",
    "right_ear",
    "left_shoulder",
    "right_shoulder",
    "left_elbow",
    "right_elbow",
    "left_wrist",
    "right_wrist",
    "left_hip",
    "right_hip",
    "left_knee",
    "right_knee",
    "left_ankle",
    "right_ankle",
];

#[derive(Debug, Clone)]
pub(crate) struct ManaBusWorkerConfig {
    pub uri: String,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    pub node_id: String,
    pub subscribe_detections: bool,
    pub subscribe_poses: bool,
    pub subscribe_segments: bool,
    pub poll_ms: u64,
    pub stale_after_ms: u64,
    pub hold_last_ms: u64,
}

#[derive(Clone, Copy)]
struct Timed<T> {
    msg: T,
    received_at: Instant,
}

pub(crate) fn spawn_source_worker(
    uri: String,
    width: u32,
    height: u32,
    fps: f32,
    tx: tokio::sync::watch::Sender<Option<StreamSignal>>,
    stop: Arc<AtomicBool>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let result = run_source_worker(uri, width, height, fps, tx.clone(), stop.clone());
        if let Err(err) = result {
            let _ = tx.send(Some(StreamSignal::Error(format!("source error: {err}"))));
        }
    })
}

fn run_source_worker(
    uri: String,
    width: u32,
    height: u32,
    fps: f32,
    tx: tokio::sync::watch::Sender<Option<StreamSignal>>,
    stop: Arc<AtomicBool>,
) -> anyhow::Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()?;

    runtime.block_on(async move {
        let source_config = robo_source::SourceConfig::from_url(&uri);
        let (mut rx, source_task) = robo_source::create_source_with_format(
            &source_config,
            width,
            height,
            fps,
            robo_source::SourcePixelFormat::Bgra,
        )
        .await
        .map_err(|err| anyhow::anyhow!(err))?;
        let _ = tx.send(Some(StreamSignal::Connected));
        let mut received_frame = false;
        let mut source_frame_id: u64 = 0;

        loop {
            if stop.load(Ordering::Relaxed) {
                break;
            }

            tokio::select! {
                frame = rx.recv() => {
                    match frame {
                        Some(frame) => {
                            received_frame = true;
                            source_frame_id += 1;
                            let stream_frame = StreamFrame {
                                source_frame_id,
                                received_at: Instant::now(),
                                frame,
                                detections: Vec::new(),
                                body_parts: None,
                                scene: None,
                                yolo_seg: None,
                            };
                            let _ = tx.send(Some(StreamSignal::Frame(stream_frame)));
                        }
                        None => {
                            if !stop.load(Ordering::Relaxed) {
                                let message = if received_frame {
                                    "source ended".to_string()
                                } else {
                                    "source ended before first frame".to_string()
                                };
                                let _ = tx.send(Some(StreamSignal::Error(message)));
                            }
                            break;
                        }
                    }
                }
                _ = tokio::time::sleep(Duration::from_millis(50)) => {}
            }
        }

        source_task.abort();
        if stop.load(Ordering::Relaxed) {
            let _ = tx.send(Some(StreamSignal::Stopped));
        }
        Ok::<(), anyhow::Error>(())
    })?;

    Ok(())
}

pub(crate) fn spawn_mana_bus_worker(
    config: ManaBusWorkerConfig,
    tx: tokio::sync::watch::Sender<Option<StreamSignal>>,
    stop: Arc<AtomicBool>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let result = run_mana_bus_worker(config, tx.clone(), stop.clone());
        if let Err(err) = result {
            let _ = tx.send(Some(StreamSignal::Error(format!(
                "mana-bus worker error: {err}"
            ))));
        }
    })
}

fn run_mana_bus_worker(
    config: ManaBusWorkerConfig,
    tx: tokio::sync::watch::Sender<Option<StreamSignal>>,
    stop: Arc<AtomicBool>,
) -> anyhow::Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()?;

    runtime.block_on(async move {
        let node = mana_bus::Node::current()?;
        let detections_sub = if config.subscribe_detections {
            Some(
                node.subscriber(&mana_bus::Topic::<DetectionMsg>::detections(
                    &config.node_id,
                ))?,
            )
        } else {
            None
        };
        let poses_sub = if config.subscribe_poses {
            Some(node.subscriber(&mana_bus::Topic::<PoseMsg>::poses(&config.node_id))?)
        } else {
            None
        };
        let segments_sub = if config.subscribe_segments {
            Some(node.subscriber(&mana_bus::Topic::<SegmentMsg>::segments(&config.node_id))?)
        } else {
            None
        };

        let source_config = robo_source::SourceConfig::from_url(&config.uri);
        let (mut rx, source_task) = robo_source::create_source_with_format(
            &source_config,
            config.width,
            config.height,
            config.fps,
            robo_source::SourcePixelFormat::Bgra,
        )
        .await
        .map_err(|err| anyhow::anyhow!(err))?;

        let _ = tx.send(Some(StreamSignal::Connected));
        let mut received_frame = false;
        let mut source_frame_id: u64 = 0;
        let mut last_detections: Option<Timed<DetectionMsg>> = None;
        let mut last_poses: Option<Timed<PoseMsg>> = None;
        let mut last_segments: Option<Timed<SegmentMsg>> = None;
        let mut held_detections: Option<Timed<Vec<Detection2D>>> = None;
        let mut held_detections_empty_since: Option<Instant> = None;
        let mut held_segments: Option<Timed<Vec<YoloSegPolygon>>> = None;
        let mut held_segments_empty_since: Option<Instant> = None;
        let poll = Duration::from_millis(config.poll_ms.max(1));
        let stale_after = Duration::from_millis(config.stale_after_ms.max(1));
        let overlay_hold = Duration::from_millis(config.hold_last_ms);

        loop {
            if stop.load(Ordering::Relaxed) {
                break;
            }

            tokio::select! {
                frame = rx.recv() => {
                    let Some(mut latest) = frame else {
                        if !stop.load(Ordering::Relaxed) {
                            let msg = if received_frame {
                                "source ended".to_string()
                            } else {
                                "source ended before first frame".to_string()
                            };
                            let _ = tx.send(Some(StreamSignal::Error(msg)));
                        }
                        break;
                    };
                    received_frame = true;

                    let mut dropped = 0u64;
                    while let Ok(newer) = rx.try_recv() {
                        latest = newer;
                        dropped += 1;
                    }
                    source_frame_id += 1 + dropped;

                    poll_bus_subscriber(detections_sub.as_ref(), &mut last_detections)?;
                    poll_bus_subscriber(poses_sub.as_ref(), &mut last_poses)?;
                    poll_bus_subscriber(segments_sub.as_ref(), &mut last_segments)?;

                    let detections = hold_last_non_empty_vec(
                        &mut held_detections,
                        &mut held_detections_empty_since,
                        mana_bus_detections(
                            fresh_msg(&last_poses, stale_after),
                            fresh_msg(&last_detections, stale_after),
                        ),
                        overlay_hold,
                    );
                    let yolo_seg = hold_last_non_empty_vec(
                        &mut held_segments,
                        &mut held_segments_empty_since,
                        fresh_msg(&last_segments, stale_after)
                            .map(segment_msg_to_yolo_seg_polygons)
                            .unwrap_or_default(),
                        overlay_hold,
                    );
                    let yolo_seg = if yolo_seg.is_empty() {
                        None
                    } else {
                        Some(Arc::new(yolo_seg))
                    };

                    let stream_frame = StreamFrame {
                        source_frame_id,
                        received_at: Instant::now(),
                        frame: latest,
                        detections,
                        body_parts: None,
                        scene: None,
                        yolo_seg,
                    };
                    let _ = tx.send(Some(StreamSignal::Frame(stream_frame)));
                }
                _ = tokio::time::sleep(poll) => {
                    poll_bus_subscriber(detections_sub.as_ref(), &mut last_detections)?;
                    poll_bus_subscriber(poses_sub.as_ref(), &mut last_poses)?;
                    poll_bus_subscriber(segments_sub.as_ref(), &mut last_segments)?;
                }
            }
        }

        source_task.abort();
        if stop.load(Ordering::Relaxed) {
            let _ = tx.send(Some(StreamSignal::Stopped));
        }
        Ok::<(), anyhow::Error>(())
    })?;

    Ok(())
}

pub(crate) fn spawn_infer_worker(
    config: InferWorkerConfig,
    tx: tokio::sync::watch::Sender<Option<StreamSignal>>,
    stop: Arc<AtomicBool>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let result = run_infer_worker(config, tx.clone(), stop.clone());
        if let Err(err) = result {
            let _ = tx.send(Some(StreamSignal::Error(format!(
                "infer worker error: {err}"
            ))));
        }
    })
}

fn run_infer_worker(
    config: InferWorkerConfig,
    tx: tokio::sync::watch::Sender<Option<StreamSignal>>,
    stop: Arc<AtomicBool>,
) -> anyhow::Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()?;

    runtime.block_on(async move {
        let source_config = robo_source::SourceConfig::from_url(&config.uri);
        let (mut rx, source_task) = robo_source::create_source_with_format(
            &source_config,
            config.width,
            config.height,
            config.fps,
            robo_source::SourcePixelFormat::Bgra,
        )
        .await
        .map_err(|err| anyhow::anyhow!(err))?;

        let ws_root = std::env::var("ROBO_HOME")
            .map(PathBuf::from)
            .ok()
            .filter(|p| p.exists())
            .or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../..")
                    .canonicalize()
                    .ok()
            })
            .unwrap_or_else(|| PathBuf::from("."));

        set_verbose(false);
        let yolo_suffix = match config.model_task.as_str() {
            "detect" | "det" => "",
            "pose" => "-pose",
            "segment" | "seg" => "-seg",
            "obb" => "-obb",
            "classify" | "cls" => "-cls",
            _ => "-pose",
        };
        let int8_sfx = if config.use_int8 { "-int8" } else { "" };
        let yolo_model_rel = format!(
            "models/{}{}{}{}.onnx",
            config.model_family.as_deref().unwrap_or("yolo26"),
            config.model_size,
            yolo_suffix,
            int8_sfx,
        );
        let yolo_model_path = ws_root.join(&yolo_model_rel);
        if !yolo_model_path.exists() {
            return Err(anyhow::anyhow!(
                "model not found: {}\nws={}",
                yolo_model_path.display(),
                ws_root.display(),
            ));
        }
        let mut yolo_ultra_cfg = UltraConfig::default();
        yolo_ultra_cfg.confidence_threshold = config.confidence;
        yolo_ultra_cfg.iou_threshold = config.nms_iou;
        let yolo_pose = Arc::new(Mutex::new(
            YOLOModel::load_with_config(&yolo_model_path, yolo_ultra_cfg)?
        ));

        let mut body_parts_model = match config.body_parts.as_ref() {
            Some(body_parts) => {
                let mut paths = BodyPartSegModelPaths::new(&body_parts.model_path);
                paths.classes_path = body_parts.classes_path.clone().map(Into::into);
                paths.colors_path = body_parts.colors_path.clone().map(Into::into);
                Some(BodyPartSegModel::with_paths(paths)?)
            }
            None => None,
        };
        let mut scene_model = match config.scene.as_ref() {
            Some(scene) => {
                let mut paths = SceneSegModelPaths::new(&scene.model_path);
                paths.classes_path = scene.classes_path.clone().map(Into::into);
                paths.colors_path = scene.colors_path.clone().map(Into::into);
                Some(SceneSegModel::with_paths(paths)?)
            }
            None => None,
        };

        // ── YOLO seg model (direct Ultralytics, async like YOLO pose) ──
        let yolo_seg_model: Option<Arc<Mutex<YOLOModel>>> = if let Some(ref seg_cfg) = config.yolo_seg {
            let model_name = seg_cfg.effective_model_name()
                .ok_or_else(|| anyhow::anyhow!("yolo_seg: need model_family + model_size"))?;
            let seg_path = ws_root.join(&model_name);
            let mut ultra_cfg = UltraConfig::default();
            ultra_cfg.confidence_threshold = seg_cfg.confidence;
            ultra_cfg.iou_threshold = seg_cfg.nms_iou;
            Some(Arc::new(Mutex::new(YOLOModel::load_with_config(&seg_path, ultra_cfg)?)))
        } else {
            None
        };
        let _ = tx.send(Some(StreamSignal::Connected));
        let mut received_frame = false;
        let mut source_frame_id: u64 = 0;
        let _yolo_every_ms = Duration::from_secs(1).div_f32(config.fps.max(0.1)) * config.infer_every_n_frames.max(1) as u32;
        let bp_every = config.body_parts_infer_every.max(1);
        let scene_every = config.scene_infer_every.max(1);
        let mut last_detections: Vec<Detection2D> = Vec::new();
        let mut last_body_parts: Option<Arc<robo_body_parts::BodyPartSegmentation>> = None;
        let mut last_scene: Option<Arc<robo_scene_seg::SceneSegmentation>> = None;
        let body_parts_enabled = config.body_parts.is_some();
        let scene_enabled = config.scene.is_some();
        let yolo_seg_enabled = config.yolo_seg.is_some();
        let yolo_seg_every = config.yolo_seg_infer_every.max(1);
        let mut last_yolo_seg: Option<Arc<Vec<YoloSegPolygon>>> = None;
        let mut yolo_seg_handle: Option<tokio::task::JoinHandle<Option<Arc<Vec<YoloSegPolygon>>>>> = None;
        let crop_tracking = config.yolo_crop_tracking && config.yolo_crop_padding_pct > 0.0;
        let crop_full_every = config.yolo_crop_full_every.max(1);
        let crop_padding = config.yolo_crop_padding_pct;
        let mut last_person_rect: Option<ImageRect> = None;
        let mut frames_since_full: u64 = 0;
        let mut yolo_handle: Option<tokio::task::JoinHandle<Vec<Detection2D>>> = None;

        loop {
            if stop.load(Ordering::Relaxed) {
                break;
            }

            tokio::select! {
                // ── Receive frame, drain backlog, optionally start YOLO ──
                frame = rx.recv() => {
                    let Some(mut latest) = frame else {
                        if !stop.load(Ordering::Relaxed) {
                            let msg = if received_frame { "source ended".to_string() }
                                       else { "source ended before first frame".to_string() };
                            let _ = tx.send(Some(StreamSignal::Error(msg)));
                        }
                        break;
                    };
                    received_frame = true;

                    // Drain all pending frames — keep only the freshest
                    let mut dropped = 0u64;
                    while let Ok(newer) = rx.try_recv() {
                        latest = newer;
                        dropped += 1;
                    }
                    source_frame_id += 1 + dropped;

                    let w = latest.width();
                    let h = latest.height();

                    // ── Decide whether to start a new YOLO inference ──
                    let do_yolo = yolo_handle.is_none()
                        && (config.infer_every_n_frames.max(1) == 1
                            || source_frame_id % config.infer_every_n_frames.max(1) as u64 == 1);
                    if do_yolo {
                        let model = yolo_pose.clone();
                        let pixels = latest.as_raw().to_vec();
                        let person_rect = last_person_rect;
                        let fsf = frames_since_full;
                        let do_full = !crop_tracking || person_rect.is_none()
                                      || fsf >= crop_full_every as u64;
                        let pad = crop_padding;
                        let prev_dets = last_detections.clone();

                        yolo_handle = Some(tokio::task::spawn_blocking(move || {
                            let mut m = model.lock().unwrap();
                            if do_full {
                                infer_yolo_pose_direct(&mut *m, &pixels, w, h)
                            } else if let Some(ref rect) =
                                person_bbox_to_padded(&prev_dets, w, h, pad, 128)
                            {
                                let cropped = bgra_crop(&pixels, w, h, rect);
                                let mut dets = infer_yolo_pose_direct(
                                    &mut *m, &cropped, rect.width, rect.height,
                                );
                                remap_detections_from_crop(
                                    &mut dets,
                                    rect.x, rect.y, rect.width, rect.height, w, h,
                                );
                                dets
                            } else {
                                infer_yolo_pose_direct(&mut *m, &pixels, w, h)
                            }
                        }));

                        frames_since_full = if do_full { 0 } else { fsf + 1 };
                    }

                    // ── Body parts: synchronous (ResNet18, fast) ──
                    let do_body_parts = body_parts_enabled
                        && (bp_every == 1 || source_frame_id % bp_every as u64 == 1);
                    let _body_parts = if do_body_parts {
                        let result = body_parts_model.as_mut().and_then(|model| {
                            let body_parts_cfg = config.body_parts.as_ref();
                            let (crop, person_rect) = best_person_crop(
                                &last_detections, w, h, model.input_size(),
                                body_parts_cfg.map(|c| c.crop_padding_pct).unwrap_or(0.15),
                                body_parts_cfg.and_then(|c| parse_crop_aspect_ratio(&c.crop_aspect_ratio, model.input_size())),
                                body_parts_cfg.map(|c| c.crop_target_person_height).unwrap_or(0.75),
                            )?;
                            match model.infer_bgra_crop(w, h, latest.as_raw(), crop) {
                                Ok(mut seg) => {
                                    seg.person_rect = Some(person_rect);
                                    Some(Arc::new(seg))
                                }
                                Err(err) => {
                                    tracing::debug!("body-parts error frame {}: {}", source_frame_id, err);
                                    None
                                }
                            }
                        });
                        if result.is_some() { last_body_parts = result.clone(); }
                        result
                    } else {
                        last_body_parts.clone()
                    };

                    // ── Scene seg: synchronous (ResNet18, fast) ──
                    let do_scene = scene_enabled
                        && (scene_every == 1 || source_frame_id % scene_every as u64 == 1);
                    let _scene = if do_scene {
                        let result = scene_model.as_mut().and_then(|model| {
                            match model.infer_bgra(w, h, latest.as_raw()) {
                                Ok(seg) => Some(Arc::new(seg)),
                                Err(err) => {
                                    tracing::debug!("scene error frame {}: {}", source_frame_id, err);
                                    None
                                }
                            }
                        });
                        if result.is_some() { last_scene = result.clone(); }
                        result
                    } else {
                        last_scene.clone()
                    };

                    // ── YOLO seg: async like YOLO pose ──
                    let do_yolo_seg = yolo_seg_enabled
                        && yolo_seg_handle.is_none()
                        && (yolo_seg_every == 1 || source_frame_id % yolo_seg_every as u64 == 1);
                    if do_yolo_seg {
                        if let Some(ref model) = yolo_seg_model {
                            let model = model.clone();
                            let pixels = latest.as_raw().to_vec();
                            yolo_seg_handle = Some(tokio::task::spawn_blocking(move || {
                                let mut m = model.lock().unwrap();
                                let img = DynamicImage::ImageRgba8(
                                    RgbaImage::from_raw(w, h, pixels)
                                        .unwrap_or_else(|| RgbaImage::new(w, h)),
                                );
                                match m.predict_image(&img, String::new()) {
                                    Ok(results) => {
                                        Some(Arc::new(yolo_seg_results_to_polygons(&results)))
                                    }
                                    Err(_) => None,
                                }
                            }));
                        }
                    }

                    // ── Send frame with CACHED detections (YOLO runs in background) ──
                    let stream_frame = StreamFrame {
                        source_frame_id,
                        received_at: Instant::now(),
                        frame: latest,
                        detections: last_detections.clone(),
                        body_parts: last_body_parts.clone(),
                        scene: last_scene.clone(),
                        yolo_seg: last_yolo_seg.clone(),
                    };
                    let _ = tx.send(Some(StreamSignal::Frame(stream_frame)));
                }

                // ── YOLO pose inference completed: update cache ──
                result = async {
                    yolo_handle.as_mut()?.await.ok()
                }, if yolo_handle.is_some() => {
                    if let Some(dets) = result {
                        last_detections = dets.clone();
                        last_person_rect = dets.iter()
                            .find(|d| d.class_label == "person"
                                     || d.class_label.contains("person"))
                            .map(|p| p.bbox);
                    }
                    yolo_handle = None;
                }

                // ── YOLO seg inference completed: update cache ──
                seg_result = async {
                    yolo_seg_handle.as_mut()?.await.ok()
                }, if yolo_seg_handle.is_some() => {
                    if let Some(Some(polygons)) = seg_result {
                        last_yolo_seg = Some(polygons);
                    }
                    yolo_seg_handle = None;
                }
            }
        }

        source_task.abort();
        if stop.load(Ordering::Relaxed) {
            let _ = tx.send(Some(StreamSignal::Stopped));
        }
        Ok::<(), anyhow::Error>(())
    })?;

    Ok(())
}

fn best_person_crop(
    detections: &[Detection2D],
    frame_width: u32,
    frame_height: u32,
    model_size: (u32, u32),
    padding_pct: f32,
    crop_aspect_ratio: Option<f32>,
    target_person_height: f32,
) -> Option<(BodyPartCropRect, BodyPartCropRect)> {
    let person = detections
        .iter()
        .filter(|detection| {
            detection.class_label == "person" || detection.class_label.contains("person")
        })
        .max_by(|a, b| {
            a.confidence
                .partial_cmp(&b.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
        })?;

    let crop = body_part_crop_from_bbox(
        frame_width,
        frame_height,
        person.bbox.min.x,
        person.bbox.min.y,
        person.bbox.max.x,
        person.bbox.max.y,
        model_size.0,
        model_size.1,
        padding_pct,
        crop_aspect_ratio,
        target_person_height,
    )?;
    let person_rect = person_rect_from_detection(person, frame_width, frame_height)?;
    Some((crop, person_rect))
}

fn parse_crop_aspect_ratio(value: &str, model_size: (u32, u32)) -> Option<f32> {
    let trimmed = value.trim().to_ascii_lowercase();
    if trimmed.is_empty() || trimmed == "model" {
        return Some(model_size.0 as f32 / model_size.1.max(1) as f32);
    }
    if let Some((w, h)) = trimmed.split_once(':') {
        let w = w.trim().parse::<f32>().ok()?;
        let h = h.trim().parse::<f32>().ok()?;
        if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 {
            return Some(w / h);
        }
        return None;
    }
    let ratio = trimmed.parse::<f32>().ok()?;
    (ratio.is_finite() && ratio > 0.0).then_some(ratio)
}

fn person_rect_from_detection(
    person: &Detection2D,
    frame_width: u32,
    frame_height: u32,
) -> Option<BodyPartCropRect> {
    if frame_width == 0 || frame_height == 0 {
        return None;
    }
    let x0 = (person.bbox.min.x.min(person.bbox.max.x).clamp(0.0, 1.0) * frame_width as f32).floor()
        as u32;
    let y0 = (person.bbox.min.y.min(person.bbox.max.y).clamp(0.0, 1.0) * frame_height as f32)
        .floor() as u32;
    let x1 = (person.bbox.min.x.max(person.bbox.max.x).clamp(0.0, 1.0) * frame_width as f32).ceil()
        as u32;
    let y1 = (person.bbox.min.y.max(person.bbox.max.y).clamp(0.0, 1.0) * frame_height as f32).ceil()
        as u32;
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    Some(BodyPartCropRect {
        x: x0,
        y: y0,
        width: x1.saturating_sub(x0).max(1),
        height: y1.saturating_sub(y0).max(1),
    })
}

// ── YOLO crop tracking: crop frame to person region, remap coords back ──

fn bgra_crop(pixels: &[u8], full_w: u32, full_h: u32, rect: &BodyPartCropRect) -> Vec<u8> {
    let crop_w = rect.width as usize;
    let crop_h = rect.height as usize;
    let total = crop_w * crop_h * 4;
    let mut cropped = vec![0u8; total];
    let fw = full_w as usize;

    for row in 0..crop_h {
        let src_y = rect.y as usize + row;
        if src_y >= full_h as usize {
            break; // past frame bottom
        }
        let src_x = rect.x.min(full_w) as usize;
        let avail_w = ((full_w - rect.x.min(full_w)) as usize).min(crop_w);
        if avail_w == 0 {
            continue;
        }
        let src_row_start = src_y * fw * 4 + src_x * 4;
        let src_end = (src_row_start + avail_w * 4).min(pixels.len());
        let src_len = src_end.saturating_sub(src_row_start);
        let dst_row_start = row * crop_w * 4;
        let copy_len = src_len.min(crop_w * 4);
        cropped[dst_row_start..dst_row_start + copy_len]
            .copy_from_slice(&pixels[src_row_start..src_row_start + copy_len]);
    }
    cropped
}

fn remap_detections_from_crop(
    detections: &mut [Detection2D],
    crop_x: u32,
    crop_y: u32,
    crop_w: u32,
    crop_h: u32,
    full_w: u32,
    full_h: u32,
) {
    let fw = full_w as f32;
    let fh = full_h as f32;
    for det in detections.iter_mut() {
        det.bbox.min.x = (det.bbox.min.x * crop_w as f32 + crop_x as f32) / fw;
        det.bbox.min.y = (det.bbox.min.y * crop_h as f32 + crop_y as f32) / fh;
        det.bbox.max.x = (det.bbox.max.x * crop_w as f32 + crop_x as f32) / fw;
        det.bbox.max.y = (det.bbox.max.y * crop_h as f32 + crop_y as f32) / fh;
        for kp in det.keypoints.iter_mut() {
            kp.point.x = (kp.point.x * crop_w as f32 + crop_x as f32) / fw;
            kp.point.y = (kp.point.y * crop_h as f32 + crop_y as f32) / fh;
        }
    }
}

fn person_bbox_to_padded(
    detections: &[Detection2D],
    frame_w: u32,
    frame_h: u32,
    padding_pct: f32,
    min_size: u32,
) -> Option<BodyPartCropRect> {
    let person = detections
        .iter()
        .filter(|d| d.class_label == "person" || d.class_label.contains("person"))
        .max_by(|a, b| {
            a.confidence
                .partial_cmp(&b.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
        })?;

    let fx0 = person.bbox.min.x.min(person.bbox.max.x);
    let fy0 = person.bbox.min.y.min(person.bbox.max.y);
    let fx1 = person.bbox.min.x.max(person.bbox.max.x);
    let fy1 = person.bbox.min.y.max(person.bbox.max.y);

    let bw = (fx1 - fx0).max(0.0);
    let bh = (fy1 - fy0).max(0.0);
    if bw <= 0.0 || bh <= 0.0 {
        return None;
    }

    let pad_x = bw * padding_pct;
    let pad_y = bh * padding_pct;

    let cx0 = (fx0 - pad_x).max(0.0);
    let cy0 = (fy0 - pad_y).max(0.0);
    let cx1 = (fx1 + pad_x).min(1.0);
    let cy1 = (fy1 + pad_y).min(1.0);

    let x = (cx0 * frame_w as f32).floor() as u32;
    let y = (cy0 * frame_h as f32).floor() as u32;
    let w = ((cx1 - cx0) * frame_w as f32).ceil() as u32;
    let h = ((cy1 - cy0) * frame_h as f32).ceil() as u32;

    let w = w.max(min_size);
    let h = h.max(min_size);

    Some(BodyPartCropRect {
        x,
        y,
        width: w.min(frame_w - x),
        height: h.min(frame_h - y),
    })
}

fn infer_yolo_pose_direct(
    model: &mut YOLOModel,
    pixels: &[u8],
    w: u32,
    h: u32,
) -> Vec<Detection2D> {
    let img = DynamicImage::ImageRgba8(
        RgbaImage::from_raw(w, h, pixels.to_vec()).unwrap_or_else(|| RgbaImage::new(w, h)),
    );
    let results = match model.predict_image(&img, String::new()) {
        Ok(r) if !r.is_empty() => r,
        _ => return Vec::new(),
    };
    let robo_dets = yolo_results_to_robo_detections(&results[0], w, h);
    robo_detections_to_contract_detections(&robo_dets, w, h)
}

fn yolo_seg_results_to_polygons(results: &[ultralytics_inference::Results]) -> Vec<YoloSegPolygon> {
    let mut out = Vec::new();
    for result in results {
        let Some(ref boxes) = result.boxes else {
            continue;
        };
        let xyxyn = boxes.xyxyn();
        let n = boxes.len();
        for i in 0..n {
            let cls_id = boxes.cls()[i] as usize;
            let class_label = result
                .names
                .get(&cls_id)
                .cloned()
                .unwrap_or_else(|| format!("class_{cls_id}"));
            let conf = boxes.conf()[i];
            let row = xyxyn.row(i);
            let (x1, y1, x2, y2) = (row[0], row[1], row[2], row[3]);
            let points = vec![
                ImagePoint::new_normalized(x1, y1),
                ImagePoint::new_normalized(x2, y1),
                ImagePoint::new_normalized(x2, y2),
                ImagePoint::new_normalized(x1, y2),
            ];
            out.push(YoloSegPolygon {
                class_label,
                confidence: conf,
                points,
            });
        }
    }
    out
}

fn poll_bus_subscriber<T>(
    subscriber: Option<&mana_bus::Subscriber<T>>,
    latest: &mut Option<Timed<T>>,
) -> anyhow::Result<()>
where
    T: Default + std::fmt::Debug + Copy + 'static,
{
    let Some(subscriber) = subscriber else {
        return Ok(());
    };

    while let Some(sample) = subscriber.try_receive()? {
        *latest = Some(Timed {
            msg: *sample,
            received_at: Instant::now(),
        });
    }
    Ok(())
}

fn fresh_msg<T>(latest: &Option<Timed<T>>, stale_after: Duration) -> Option<&T> {
    latest
        .as_ref()
        .filter(|sample| sample.received_at.elapsed() <= stale_after)
        .map(|sample| &sample.msg)
}

fn hold_last_non_empty_vec<T: Clone>(
    held: &mut Option<Timed<Vec<T>>>,
    empty_since: &mut Option<Instant>,
    incoming: Vec<T>,
    hold_for: Duration,
) -> Vec<T> {
    let now = Instant::now();
    if !incoming.is_empty() {
        *held = Some(Timed {
            msg: incoming.clone(),
            received_at: now,
        });
        *empty_since = None;
        return incoming;
    }
    if hold_for.is_zero() {
        *held = None;
        *empty_since = Some(now);
        return Vec::new();
    }

    if let Some(sample) = held.as_ref() {
        let first_empty = *empty_since.get_or_insert(now);
        if now.duration_since(first_empty) <= hold_for {
            return sample.msg.clone();
        }
    }

    *held = None;
    Vec::new()
}

fn mana_bus_detections(
    pose_msg: Option<&PoseMsg>,
    detection_msg: Option<&DetectionMsg>,
) -> Vec<Detection2D> {
    if let Some(pose_msg) = pose_msg {
        let pose_detections = pose_msg_to_detections(pose_msg);
        if !pose_detections.is_empty() {
            return pose_detections;
        }
    }
    detection_msg.map_or_else(Vec::new, detection_msg_to_detections)
}

fn pose_msg_to_detections(msg: &PoseMsg) -> Vec<Detection2D> {
    let frame_w = msg.frame_w.max(1);
    let frame_h = msg.frame_h.max(1);
    msg.as_slice()
        .iter()
        .map(|pose| Detection2D {
            id: DetectionId::new(),
            class_label: "person".into(),
            confidence: pose.confidence,
            bbox: normalized_bbox(pose.bbox, frame_w, frame_h),
            keypoints: pose
                .keypoints
                .iter()
                .zip(COCO_KEYPOINT_LABELS)
                .map(|(kp, label)| Keypoint2D {
                    label: label.into(),
                    point: ImagePoint {
                        x: normalize_pixel(kp.x, frame_w),
                        y: normalize_pixel(kp.y, frame_h),
                    },
                    confidence: kp.confidence,
                })
                .collect(),
        })
        .collect()
}

fn detection_msg_to_detections(msg: &DetectionMsg) -> Vec<Detection2D> {
    let frame_w = msg.frame_w.max(1);
    let frame_h = msg.frame_h.max(1);
    msg.as_slice()
        .iter()
        .map(|det| Detection2D {
            id: DetectionId::new(),
            class_label: detection_label(det.class_id),
            confidence: det.confidence,
            bbox: normalized_bbox(det.bbox, frame_w, frame_h),
            keypoints: Vec::new(),
        })
        .collect()
}

fn segment_msg_to_yolo_seg_polygons(msg: &SegmentMsg) -> Vec<YoloSegPolygon> {
    let frame_w = msg.frame_w.max(1);
    let frame_h = msg.frame_h.max(1);
    msg.as_slice()
        .iter()
        .map(|segment| {
            let class_label = if segment.class_name_str().is_empty() {
                detection_label(segment.class_id)
            } else {
                segment.class_name_str().to_string()
            };
            let points = segment
                .points()
                .iter()
                .map(|point| {
                    ImagePoint::new_normalized(
                        normalize_pixel(point.x, frame_w),
                        normalize_pixel(point.y, frame_h),
                    )
                })
                .collect();
            YoloSegPolygon {
                class_label,
                confidence: segment.confidence,
                points,
            }
        })
        .collect()
}

fn detection_label(class_id: u16) -> String {
    if class_id == 0 {
        "person".into()
    } else {
        format!("class_{class_id}")
    }
}

fn normalized_bbox(bbox: [f32; 4], frame_w: u32, frame_h: u32) -> ImageRect {
    ImageRect {
        min: ImagePoint {
            x: normalize_pixel(bbox[0], frame_w),
            y: normalize_pixel(bbox[1], frame_h),
        },
        max: ImagePoint {
            x: normalize_pixel(bbox[2], frame_w),
            y: normalize_pixel(bbox[3], frame_h),
        },
    }
}

fn normalize_pixel(value: f32, extent: u32) -> f32 {
    if extent == 0 {
        0.0
    } else {
        (value / extent as f32).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use robo_contracts::{DetectionId, ImagePoint, ImageRect};

    fn detection(label: &str, confidence: f32, min: (f32, f32), max: (f32, f32)) -> Detection2D {
        Detection2D {
            id: DetectionId::new(),
            class_label: label.into(),
            confidence,
            bbox: ImageRect {
                min: ImagePoint { x: min.0, y: min.1 },
                max: ImagePoint { x: max.0, y: max.1 },
            },
            keypoints: Vec::new(),
        }
    }

    #[test]
    fn remap_detections_from_crop_shifts_coordinates() {
        let mut dets = vec![detection("person", 0.9, (0.2, 0.1), (0.8, 0.9))];
        dets[0].keypoints = vec![robo_contracts::Keypoint2D {
            label: "nose".into(),
            point: ImagePoint { x: 0.5, y: 0.2 },
            confidence: 0.9,
        }];

        remap_detections_from_crop(&mut dets, 100, 50, 400, 300, 800, 600);

        let d = &dets[0];
        assert!((d.bbox.min.x - 0.225).abs() < 0.01); // (0.2*400+100)/800 = 180/800 = 0.225
        assert!((d.bbox.min.y - 0.133).abs() < 0.01); // (0.1*300+50)/600 = 80/600 = 0.133...
        assert!((d.keypoints[0].point.x - 0.375).abs() < 0.01); // (0.5*400+100)/800 = 0.375
        assert!((d.keypoints[0].point.y - 0.183).abs() < 0.01);
    }

    #[test]
    fn person_bbox_to_padded_expands_region() {
        let dets = vec![detection("person", 0.9, (0.3, 0.3), (0.7, 0.7))];
        let rect = person_bbox_to_padded(&dets, 800, 600, 0.5, 200).unwrap();
        // bbox is 0.3-0.7 = 0.4 wide/high; padding = 0.4*0.5 = 0.2 each side
        // expanded: 0.1-0.9 normalized
        // In pixels: 0.1*800=80, 0.1*600=60, width=0.8*800=640, height=0.8*600=480
        assert!(rect.x <= 80);
        assert!(rect.y <= 60);
        assert!(rect.width >= 640);
        assert!(rect.height >= 480);
    }

    #[test]
    fn best_person_crop_uses_highest_confidence_person() {
        let detections = vec![
            detection("person", 0.4, (0.1, 0.1), (0.2, 0.2)),
            detection("person", 0.9, (0.4, 0.2), (0.6, 0.8)),
        ];

        let (crop, person_rect) =
            best_person_crop(&detections, 640, 360, (640, 360), 0.15, Some(1.0), 0.75).unwrap();
        let crop_center_x = crop.x + crop.width / 2;

        assert!(crop_center_x > 280);
        assert!(crop_center_x < 360);
        assert!(crop.x + crop.width <= 640);
        assert!(crop.height > 200);
        assert_eq!(person_rect.x, 256);
        assert_eq!(person_rect.y, 72);
        assert_eq!(person_rect.width, 128);
        assert_eq!(person_rect.height, 216);
    }

    #[test]
    fn best_person_crop_returns_none_without_person() {
        let detections = vec![detection("car", 0.9, (0.1, 0.1), (0.5, 0.5))];

        assert!(
            best_person_crop(&detections, 640, 360, (640, 360), 0.15, Some(1.0), 0.75).is_none()
        );
    }

    #[test]
    fn parses_crop_aspect_ratios() {
        assert!((parse_crop_aspect_ratio("1:1", (640, 360)).unwrap() - 1.0).abs() < 0.001);
        assert!((parse_crop_aspect_ratio("1:2", (640, 360)).unwrap() - 0.5).abs() < 0.001);
        assert!((parse_crop_aspect_ratio("model", (640, 360)).unwrap() - 1.777).abs() < 0.01);
    }

    #[test]
    fn pose_msg_to_detections_normalizes_coco_keypoints() {
        let mut msg = PoseMsg::default();
        msg.frame_w = 640;
        msg.frame_h = 480;
        msg.count = 1;
        msg.poses[0].confidence = 0.91;
        msg.poses[0].bbox = [64.0, 48.0, 320.0, 240.0];
        msg.poses[0].keypoints[0] = mana_bus::payload::PoseKeypoint {
            x: 160.0,
            y: 96.0,
            confidence: 0.8,
        };

        let detections = pose_msg_to_detections(&msg);

        assert_eq!(detections.len(), 1);
        assert_eq!(detections[0].class_label, "person");
        assert!((detections[0].bbox.min.x - 0.1).abs() < 0.001);
        assert!((detections[0].bbox.max.y - 0.5).abs() < 0.001);
        let nose = detections[0]
            .keypoints
            .iter()
            .find(|kp| kp.label == "nose")
            .unwrap();
        assert!((nose.point.x - 0.25).abs() < 0.001);
        assert!((nose.point.y - 0.2).abs() < 0.001);
        assert!((nose.confidence - 0.8).abs() < 0.001);
    }

    #[test]
    fn detection_msg_is_fallback_when_pose_is_not_fresh() {
        let mut msg = DetectionMsg::default();
        msg.frame_w = 640;
        msg.frame_h = 480;
        msg.count = 1;
        msg.detections[0] = mana_bus::payload::Detection {
            class_id: 0,
            _pad: [0; 2],
            confidence: 0.7,
            bbox: [32.0, 48.0, 64.0, 96.0],
        };

        let detections = mana_bus_detections(None, Some(&msg));

        assert_eq!(detections.len(), 1);
        assert_eq!(detections[0].class_label, "person");
        assert!((detections[0].bbox.min.x - 0.05).abs() < 0.001);
        assert!(detections[0].keypoints.is_empty());
    }

    #[test]
    fn detection_msg_is_fallback_when_pose_is_empty() {
        let pose = PoseMsg::default();
        let mut msg = DetectionMsg::default();
        msg.frame_w = 640;
        msg.frame_h = 480;
        msg.count = 1;
        msg.detections[0] = mana_bus::payload::Detection {
            class_id: 0,
            _pad: [0; 2],
            confidence: 0.7,
            bbox: [32.0, 48.0, 64.0, 96.0],
        };

        let detections = mana_bus_detections(Some(&pose), Some(&msg));

        assert_eq!(detections.len(), 1);
        assert_eq!(detections[0].class_label, "person");
        assert!(detections[0].keypoints.is_empty());
    }

    #[test]
    fn segment_msg_to_yolo_seg_polygon_normalizes_points() {
        let mut msg = SegmentMsg::default();
        msg.frame_w = 640;
        msg.frame_h = 480;
        assert!(msg.push_segment(
            1,
            "bed",
            0.66,
            [0.0; 4],
            &[(64.0, 48.0), (320.0, 48.0), (320.0, 240.0)]
        ));

        let polygons = segment_msg_to_yolo_seg_polygons(&msg);

        assert_eq!(polygons.len(), 1);
        assert_eq!(polygons[0].class_label, "bed");
        assert!((polygons[0].confidence - 0.66).abs() < 0.001);
        assert!((polygons[0].points[0].x - 0.1).abs() < 0.001);
        assert!((polygons[0].points[2].y - 0.5).abs() < 0.001);
    }

    #[test]
    fn fresh_msg_expires_after_stale_duration() {
        let fresh = Some(Timed {
            msg: 7u32,
            received_at: Instant::now(),
        });
        let stale = Some(Timed {
            msg: 8u32,
            received_at: Instant::now() - Duration::from_millis(600),
        });

        assert_eq!(fresh_msg(&fresh, Duration::from_millis(500)), Some(&7));
        assert_eq!(fresh_msg(&stale, Duration::from_millis(500)), None);
    }

    #[test]
    fn hold_last_non_empty_vec_keeps_previous_through_empty_gap() {
        let mut held = None;
        let mut empty_since = None;

        let first = hold_last_non_empty_vec(
            &mut held,
            &mut empty_since,
            vec![1u32],
            Duration::from_millis(500),
        );
        let held_empty = hold_last_non_empty_vec(
            &mut held,
            &mut empty_since,
            Vec::new(),
            Duration::from_millis(500),
        );

        assert_eq!(first, vec![1]);
        assert_eq!(held_empty, vec![1]);
        assert!(empty_since.is_some());
    }

    #[test]
    fn hold_last_non_empty_vec_clears_after_hold_window() {
        let mut held = Some(Timed {
            msg: vec![1u32],
            received_at: Instant::now(),
        });
        let mut empty_since = Some(Instant::now() - Duration::from_millis(600));

        let cleared = hold_last_non_empty_vec(
            &mut held,
            &mut empty_since,
            Vec::new(),
            Duration::from_millis(500),
        );

        assert!(cleared.is_empty());
        assert!(held.is_none());
    }

    #[test]
    fn hold_last_non_empty_vec_zero_duration_disables_hold() {
        let mut held = Some(Timed {
            msg: vec![1u32],
            received_at: Instant::now(),
        });
        let mut empty_since = None;

        let cleared =
            hold_last_non_empty_vec(&mut held, &mut empty_since, Vec::new(), Duration::ZERO);

        assert!(cleared.is_empty());
        assert!(held.is_none());
        assert!(empty_since.is_some());
    }
}
