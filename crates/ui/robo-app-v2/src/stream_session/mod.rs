mod pipeline;
mod presenter;
mod snapshot;
mod worker;

pub use snapshot::{DetectionInfo, KeypointInfo, StreamRunState, StreamSnapshot};

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use gpui::{Context, RenderImage, Task};
use image::{Frame, Rgba as ImageRgba, RgbaImage};
use robo_contracts::{
    CanvasLayer, FillStyle, ImagePoint, OverlayPrimitive, Rgba as ContractRgba, StrokeStyle,
};
use robo_scene_seg::SceneSegmentation;
use smallvec::SmallVec;

use crate::config::{ProjectConfig, ProjectConfigExt, ResolvedStreamSource, StreamStatus};
use pipeline::make_pipeline;
use robo_body_parts::{
    BodyPartCropRect, BodyPartGridCell, BodyPartGridConfig, BodyPartPolygonConfig,
    BodyPartSegmentation, aggregate_body_part_grid, build_body_part_polygons,
};
use robo_session::{InferWorkerConfig, Pipeline};
use snapshot::StreamSignal;
use worker::{ManaBusWorkerConfig, spawn_infer_worker, spawn_mana_bus_worker, spawn_source_worker};

pub struct StreamSession {
    project: ProjectConfig,
    source: Option<ResolvedStreamSource>,
    pipeline: Pipeline<Arc<RenderImage>>,
    state: StreamRunState,
    latest_frame: Option<Arc<RenderImage>>,
    frame_size: Option<(u32, u32)>,
    frame_count: u64,
    source_frame_count: u64,
    dropped_frame_count: u64,
    last_source_frame_id: u64,
    delivery_latency_ms: Option<f32>,
    render_image_build_ms: Option<f32>,
    target_fps: f32,
    observed_fps: f32,
    message: String,
    sample_started_at: Instant,
    sample_frames: u64,
    user_requested_stop: bool,
    worker: Option<StreamWorker>,
    pump_task: Option<Task<()>>,
    inference_active: bool,
    inference_model_name: Option<String>,
    body_parts_requested: bool,
    scene_model_name: Option<String>,
    latest_scene_mask: Option<Arc<RenderImage>>,
    scene_class_count: usize,
    body_parts_model_name: Option<String>,
    latest_body_part_mask: Option<Arc<RenderImage>>,
    latest_body_part_cells: Vec<BodyPartGridCell>,
    latest_body_part_polygon_layer: Option<CanvasLayer>,
    latest_body_part_diagnostic_layer: Option<CanvasLayer>,
    body_parts_polygon_count: usize,
    body_parts_cell_size_px: Option<u32>,
    latest_yolo_seg_polygons: Option<Vec<snapshot::YoloSegPolygon>>,
}

struct StreamWorker {
    stop: Arc<AtomicBool>,
    #[allow(dead_code)]
    handle: std::thread::JoinHandle<()>,
}

impl StreamWorker {
    fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Drop for StreamWorker {
    fn drop(&mut self) {
        self.stop();
    }
}

impl StreamSession {
    pub fn new(project: ProjectConfig, _cx: &mut Context<Self>) -> Self {
        let source = active_source(&project);
        let target_fps = stream_target_fps(source.as_ref(), &project);
        let pipeline = make_pipeline(&project.engine);
        let mana_bus_active = mana_bus_enabled(&project);
        let state = match &source {
            Some(source) if source.status == StreamStatus::Missing => StreamRunState::Missing,
            Some(_) => StreamRunState::Configured,
            None => StreamRunState::Missing,
        };

        let message = match &source {
            Some(source) if source.status == StreamStatus::Missing => {
                format!("{} is missing its URI", source.label)
            }
            Some(source) => format!("{} configured", source.label),
            None => "no stream configured".to_string(),
        };

        let inference_model_name = if let Some(bus) = active_mana_bus_config(&project) {
            Some(format!("mana-bus:{}", bus.node_id))
        } else {
            project
                .engine
                .inference
                .as_ref()
                .and_then(|inf| inf.effective_model_name())
                .map(|name| file_name_from_path(&name))
        };
        let body_parts_model_name = project
            .engine
            .inference
            .as_ref()
            .and_then(|inf| inf.body_parts.as_ref())
            .filter(|cfg| cfg.enabled)
            .map(|cfg| file_name_from_path(&cfg.model_path));
        let scene_model_name = project
            .engine
            .inference
            .as_ref()
            .and_then(|inf| inf.scene.as_ref())
            .filter(|cfg| cfg.enabled)
            .map(|cfg| file_name_from_path(&cfg.model_path));

        Self {
            project,
            source,
            pipeline,
            state,
            latest_frame: None,
            frame_size: None,
            frame_count: 0,
            source_frame_count: 0,
            dropped_frame_count: 0,
            last_source_frame_id: 0,
            delivery_latency_ms: None,
            render_image_build_ms: None,
            target_fps,
            observed_fps: 0.0,
            message,
            sample_started_at: Instant::now(),
            sample_frames: 0,
            user_requested_stop: false,
            worker: None,
            pump_task: None,
            inference_active: mana_bus_active,
            inference_model_name,
            body_parts_requested: false,
            scene_model_name,
            latest_scene_mask: None,
            scene_class_count: 0,
            body_parts_model_name,
            latest_body_part_mask: None,
            latest_body_part_cells: Vec::new(),
            latest_body_part_polygon_layer: None,
            latest_body_part_diagnostic_layer: None,
            body_parts_polygon_count: 0,
            body_parts_cell_size_px: None,
            latest_yolo_seg_polygons: None,
        }
    }

    pub fn snapshot(&self) -> StreamSnapshot {
        let inference_can_start = has_inference_source(&self.project)
            && matches!(self.state, StreamRunState::Starting | StreamRunState::Live);
        let inference_running = self.inference_active
            && matches!(self.state, StreamRunState::Starting | StreamRunState::Live);
        let body_parts_available = self.body_parts_enabled();
        let body_parts_active =
            body_parts_available && self.body_parts_requested && inference_running;
        let mut canvas_layers = self.pipeline.layers();
        if let Some(layer) = self.latest_body_part_polygon_layer.clone() {
            canvas_layers.push(layer);
        }
        if let Some(layer) = self.latest_body_part_diagnostic_layer.clone() {
            canvas_layers.push(layer);
        }
        if let Some(ref polys) = self.latest_yolo_seg_polygons {
            canvas_layers.push(yolo_seg_canvas_layer(polys));
        }

        StreamSnapshot {
            source: self.source.clone(),
            state: self.state,
            latest_frame: self.latest_frame.clone(),
            scene_mask: self.latest_scene_mask.clone(),
            body_parts_mask: self.latest_body_part_mask.clone(),
            frame_size: self.frame_size,
            frame_count: self.frame_count,
            source_frame_count: self.source_frame_count,
            dropped_frame_count: self.dropped_frame_count,
            target_fps: self.target_fps,
            observed_fps: self.observed_fps,
            delivery_latency_ms: self.delivery_latency_ms,
            render_image_build_ms: self.render_image_build_ms,
            canvas_revision: Some(self.pipeline.revision()),
            canvas_layers,
            geometry_evaluations: self.pipeline.geometry_evaluations(),
            message: self.message.clone(),
            inference_active: self.inference_active,
            inference_model_name: self.inference_model_name.clone(),
            inference_can_start,
            scene_active: self.scene_enabled() && inference_running,
            scene_available: self.scene_enabled(),
            scene_model_name: self.scene_model_name.clone(),
            scene_mask_active: self.latest_scene_mask.is_some(),
            scene_class_count: self.scene_class_count,
            body_parts_available,
            body_parts_requested: self.body_parts_requested,
            body_parts_active,
            body_parts_model_name: self.body_parts_model_name.clone(),
            body_parts_mask_active: self.latest_body_part_mask.is_some(),
            body_parts_cell_count: self.latest_body_part_cells.len(),
            body_parts_polygon_count: self.body_parts_polygon_count,
            body_parts_cell_size_px: self.body_parts_cell_size_px,
            body_parts_opacity: self.body_parts_opacity(),
            body_part_cells: self.latest_body_part_cells.clone(),
            yolo_seg_polygons: self.latest_yolo_seg_polygons.clone(),
            detection_count: self.pipeline.detection_count(),
            person_count: self.pipeline.person_count(),
            detections: self
                .pipeline
                .latest_detections()
                .iter()
                .map(|d| d.into())
                .collect(),
        }
    }

    #[allow(dead_code)]
    pub fn session_revision(&self) -> u64 {
        self.pipeline.revision()
    }

    pub fn start(&mut self, cx: &mut Context<Self>) {
        if matches!(self.state, StreamRunState::Starting | StreamRunState::Live) {
            return;
        }

        self.stop_worker();
        self.source = active_source(&self.project);
        self.target_fps = stream_target_fps(self.source.as_ref(), &self.project);
        let Some(source) = self.source.clone() else {
            self.state = StreamRunState::Missing;
            self.message = "no stream configured".to_string();
            cx.notify();
            return;
        };

        let Some(uri) = source.resolved_uri.clone() else {
            self.state = StreamRunState::Missing;
            self.message = format!("{} is missing its URI", source.label);
            cx.notify();
            return;
        };

        let geometry_rules: Vec<robo_contracts::GeometryRule> = self
            .project
            .engine
            .geometry
            .as_ref()
            .map(|geo| geo.zones.iter().map(|z| z.to_geometry_rule()).collect())
            .unwrap_or_default();

        self.pipeline
            .bind_stream(&source.id, &source.label, &uri, geometry_rules);
        self.pipeline.configure_from_engine(&source.id);

        let (width, height) = source.decode_size.unwrap_or((640, 480));
        let fps = self.target_fps.max(0.1);
        let (tx, mut rx) = tokio::sync::watch::channel(None::<StreamSignal>);
        let stop = Arc::new(AtomicBool::new(false));

        let handle = if let Some(config) = mana_bus_worker_config_from_project(
            &self.project,
            uri.clone(),
            width,
            height,
            fps,
            self.inference_active,
        ) {
            spawn_mana_bus_worker(config, tx, stop.clone())
        } else if let Some(config) = infer_worker_config_from_project(
            &self.project,
            uri.clone(),
            width,
            height,
            fps,
            self.inference_active,
            self.body_parts_requested,
        ) {
            spawn_infer_worker(config, tx, stop.clone())
        } else {
            spawn_source_worker(uri, width, height, fps, tx, stop.clone())
        };
        self.worker = Some(StreamWorker { stop, handle });
        self.state = StreamRunState::Starting;
        self.latest_frame = None;
        self.latest_scene_mask = None;
        self.scene_class_count = 0;
        self.latest_yolo_seg_polygons = None;
        self.clear_body_part_overlays();
        self.frame_size = Some((width, height));
        self.frame_count = 0;
        self.source_frame_count = 0;
        self.dropped_frame_count = 0;
        self.last_source_frame_id = 0;
        self.delivery_latency_ms = None;
        self.render_image_build_ms = None;
        self.observed_fps = 0.0;
        self.sample_frames = 0;
        self.sample_started_at = Instant::now();
        self.user_requested_stop = false;
        self.message = format!("connecting {}", source.label);

        self.pump_task = Some(cx.spawn(async move |this, cx| {
            loop {
                match rx.changed().await {
                    Ok(()) => {
                        if let Some(signal) = rx.borrow_and_update().clone() {
                            let is_terminal =
                                matches!(signal, StreamSignal::Stopped | StreamSignal::Error(_));
                            if this
                                .update(cx, |this, cx| {
                                    this.apply_signal(signal);
                                    cx.notify();
                                })
                                .is_err()
                            {
                                return;
                            }
                            if is_terminal {
                                break;
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
        }));

        cx.notify();
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) {
        self.body_parts_requested = false;
        self.clear_body_part_overlays();
        if self.worker.is_some() {
            self.user_requested_stop = true;
            self.state = StreamRunState::Stopping;
            self.message = "stopping stream".to_string();
            self.stop_worker();
        } else {
            self.state = self.configured_state();
            self.message = "stream stopped".to_string();
        }
        cx.notify();
    }

    pub fn toggle_inference(&mut self, cx: &mut Context<Self>) {
        if !has_inference_source(&self.project) {
            return;
        }

        self.inference_active = !self.inference_active;
        if !self.inference_active {
            self.body_parts_requested = false;
            self.clear_body_part_overlays();
        }

        self.restart_worker_if_running(cx);

        cx.notify();
    }

    pub fn toggle_body_parts(&mut self, cx: &mut Context<Self>) {
        if !self.can_toggle_body_parts() {
            return;
        }

        self.body_parts_requested = !self.body_parts_requested;
        if !self.body_parts_requested {
            self.clear_body_part_overlays();
        }

        self.restart_worker_if_running(cx);
        cx.notify();
    }

    pub fn toggle_class_visibility(&mut self, class_label: &str, visible: bool) {
        self.pipeline.set_class_visibility(class_label, visible);
    }

    fn apply_signal(&mut self, signal: StreamSignal) {
        match signal {
            StreamSignal::Connected => {
                self.state = StreamRunState::Starting;
                self.message = "source opened, waiting for frames".to_string();
            }
            StreamSignal::Frame(stream_frame) => {
                let width = stream_frame.frame.width();
                let height = stream_frame.frame.height();
                let source_frame_id = stream_frame.source_frame_id;
                let frame = stream_frame.frame;
                let detections = stream_frame.detections;
                let body_parts = stream_frame.body_parts;
                let scene = stream_frame.scene;
                let yolo_seg = stream_frame.yolo_seg;
                let received_at = stream_frame.received_at;

                let delta = source_frame_id.saturating_sub(self.last_source_frame_id);
                if delta > 1 {
                    self.dropped_frame_count += delta - 1;
                }
                self.last_source_frame_id = source_frame_id;
                self.source_frame_count = source_frame_id;
                let elapsed = received_at.elapsed().as_secs_f32() * 1000.0;
                self.delivery_latency_ms = Some(elapsed);

                let output = self.pipeline.process_frame(
                    frame,
                    width,
                    height,
                    source_frame_id,
                    detections,
                    received_at,
                );

                self.render_image_build_ms = output.render_image_build_ms;
                self.latest_frame = output.render_image;
                self.frame_size = Some(output.frame_size);
                self.update_scene_overlay(scene.as_deref(), width, height);
                self.update_body_part_overlays(body_parts.as_deref(), width, height);
                self.latest_yolo_seg_polygons = yolo_seg.as_ref().map(|seg| (**seg).clone());
                self.frame_count += 1;
                self.sample_frames += 1;
                self.state = StreamRunState::Live;
                self.message = format!("live frame {}", self.frame_count);
                self.update_fps();
            }
            StreamSignal::Error(message) => {
                if !self.user_requested_stop {
                    self.state = StreamRunState::Error;
                    self.message = message;
                } else {
                    self.state = self.configured_state();
                    self.message = "stream stopped".to_string();
                }
                self.stop_worker();
                self.user_requested_stop = false;
            }
            StreamSignal::Stopped => {
                self.state = self.configured_state();
                self.message = "stream stopped".to_string();
                self.stop_worker();
                self.user_requested_stop = false;
            }
        }
    }

    fn update_fps(&mut self) {
        let elapsed = self.sample_started_at.elapsed();
        if elapsed >= Duration::from_secs(1) {
            self.observed_fps = self.sample_frames as f32 / elapsed.as_secs_f32();
            self.sample_frames = 0;
            self.sample_started_at = Instant::now();
        }
    }

    fn configured_state(&self) -> StreamRunState {
        match &self.source {
            Some(source) if source.status == StreamStatus::Missing => StreamRunState::Missing,
            Some(_) => StreamRunState::Configured,
            None => StreamRunState::Missing,
        }
    }

    fn stop_worker(&mut self) {
        if let Some(worker) = self.worker.take() {
            worker.stop();
        }
    }

    fn restart_worker_if_running(&mut self, cx: &mut Context<Self>) {
        let was_running = matches!(
            self.state,
            StreamRunState::Starting | StreamRunState::Live | StreamRunState::Stopping
        );

        if was_running {
            self.stop_worker();
            self.pump_task = None;
            self.user_requested_stop = false;
            self.state = StreamRunState::Configured;
            self.start(cx);
        }
    }

    fn scene_enabled(&self) -> bool {
        if mana_bus_enabled(&self.project) {
            return false;
        }
        self.project
            .engine
            .inference
            .as_ref()
            .and_then(|inf| inf.scene.as_ref())
            .is_some_and(|cfg| cfg.enabled)
    }

    fn scene_opacity(&self) -> f32 {
        self.project
            .engine
            .inference
            .as_ref()
            .and_then(|inf| inf.scene.as_ref())
            .map(|cfg| cfg.opacity)
            .unwrap_or(0.35)
    }

    fn body_parts_enabled(&self) -> bool {
        if mana_bus_enabled(&self.project) {
            return false;
        }
        self.project
            .engine
            .inference
            .as_ref()
            .and_then(|inf| inf.body_parts.as_ref())
            .is_some_and(|cfg| cfg.enabled)
    }

    fn can_toggle_body_parts(&self) -> bool {
        self.body_parts_enabled()
            && self.inference_active
            && matches!(self.state, StreamRunState::Live)
    }

    fn body_parts_opacity(&self) -> f32 {
        self.project
            .engine
            .inference
            .as_ref()
            .and_then(|inf| inf.body_parts.as_ref())
            .map(|cfg| cfg.opacity)
            .unwrap_or(0.45)
    }

    fn body_parts_cell_size_px(&self) -> u32 {
        self.source
            .as_ref()
            .and_then(|source| source.grid.as_ref())
            .map(|grid| grid.spatial.cell_size.max(1))
            .unwrap_or(32)
    }

    fn clear_body_part_overlays(&mut self) {
        self.latest_body_part_mask = None;
        self.latest_body_part_cells.clear();
        self.latest_body_part_polygon_layer = None;
        self.latest_body_part_diagnostic_layer = None;
        self.body_parts_polygon_count = 0;
        self.body_parts_cell_size_px = None;
    }

    fn update_scene_overlay(
        &mut self,
        scene: Option<&robo_scene_seg::SceneSegmentation>,
        width: u32,
        height: u32,
    ) {
        self.latest_scene_mask = None;
        self.scene_class_count = 0;

        let Some(segmentation) = scene else {
            return;
        };
        let Some(cfg) = self
            .project
            .engine
            .inference
            .as_ref()
            .and_then(|inf| inf.scene.as_ref())
            .filter(|cfg| cfg.enabled)
            .cloned()
        else {
            return;
        };

        let class_ids = scene_mask_class_ids(segmentation, &cfg.include_classes);
        self.scene_class_count = class_ids.len();
        if class_ids.is_empty() {
            return;
        }

        self.latest_scene_mask = Some(scene_mask_render_image(
            segmentation,
            width,
            height,
            self.scene_opacity(),
            cfg.mask_min_confidence,
            &class_ids,
        ));
    }

    fn update_body_part_overlays(
        &mut self,
        body_parts: Option<&robo_body_parts::BodyPartSegmentation>,
        width: u32,
        height: u32,
    ) {
        self.clear_body_part_overlays();

        if !self.body_parts_requested {
            return;
        }

        let Some(segmentation) = body_parts else {
            return;
        };
        let Some(cfg) = self
            .project
            .engine
            .inference
            .as_ref()
            .and_then(|inf| inf.body_parts.as_ref())
            .filter(|cfg| cfg.enabled)
            .cloned()
        else {
            return;
        };

        if cfg.overlay_mode.shows_mask() {
            self.latest_body_part_mask = Some(body_part_mask_render_image(
                segmentation,
                width,
                height,
                cfg.opacity,
                cfg.mask_min_confidence,
                cfg.mask_clip_to_person_bbox,
            ));
        }

        if cfg.show_crop_region {
            self.latest_body_part_diagnostic_layer =
                body_part_diagnostic_layer(segmentation, width, height);
        }

        if cfg.overlay_mode.shows_grid() {
            let grid_config = BodyPartGridConfig {
                cell_size_px: self.body_parts_cell_size_px(),
                min_coverage: cfg.min_coverage,
                min_confidence: cfg.mask_min_confidence,
                clip_to_person_bbox: cfg.mask_clip_to_person_bbox,
                fill_internal_gaps: true,
            };
            let summary = aggregate_body_part_grid(segmentation, width, height, grid_config);
            self.body_parts_cell_size_px = Some(summary.cell_size_px);
            self.latest_body_part_cells = summary.cells;
        }

        if cfg.overlay_mode.shows_polygons() {
            let polygons = build_body_part_polygons(
                segmentation,
                width,
                height,
                BodyPartPolygonConfig {
                    min_area_px: cfg.polygon_min_area_px,
                    simplify_px: cfg.polygon_simplify_px,
                    max_points: cfg.polygon_max_points,
                },
            );
            self.body_parts_polygon_count = polygons.len();
            self.latest_body_part_polygon_layer =
                body_part_polygon_layer(polygons, width, height, cfg.opacity);
        }
    }
}

fn infer_worker_config_from_project(
    project: &ProjectConfig,
    uri: String,
    width: u32,
    height: u32,
    fps: f32,
    inference_active: bool,
    body_parts_requested: bool,
) -> Option<InferWorkerConfig> {
    if !inference_active {
        return None;
    }
    if mana_bus_enabled(project) {
        return None;
    }

    let inf = project.engine.inference.as_ref()?;
    let has_model = inf.model_path.is_some() || inf.model_family.is_some();
    if !has_model {
        return None;
    }
    Some(InferWorkerConfig {
        uri,
        model_path: inf.model_path.clone(),
        model_family: inf.model_family.clone(),
        model_size: inf.model_size.clone().unwrap_or_else(|| "n".into()),
        model_task: inf.model_task.clone().unwrap_or_else(|| "pose".into()),
        use_int8: inf.use_int8,
        width,
        height,
        fps,
        confidence: inf.confidence,
        keypoint_confidence: inf.keypoint_confidence,
        nms_iou: inf.nms_iou,
        infer_every_n_frames: inf.infer_every_n_frames,
        body_parts_infer_every: inf
            .body_parts
            .as_ref()
            .map(|bp| bp.infer_every_n_frames)
            .unwrap_or(6),
        scene_infer_every: inf
            .scene
            .as_ref()
            .map(|s| s.infer_every_n_frames)
            .unwrap_or(6),
        yolo_seg_infer_every: inf
            .yolo_seg
            .as_ref()
            .map(|s| s.infer_every_n_frames)
            .unwrap_or(5),
        yolo_crop_tracking: inf.yolo_crop_tracking,
        yolo_crop_full_every: inf.yolo_crop_full_every,
        yolo_crop_padding_pct: inf.yolo_crop_padding_pct,
        body_parts: inf
            .body_parts
            .clone()
            .filter(|cfg| cfg.enabled && body_parts_requested),
        scene: inf.scene.clone().filter(|cfg| cfg.enabled),
        yolo_seg: inf.yolo_seg.clone().filter(|cfg| cfg.enabled),
    })
}

fn mana_bus_worker_config_from_project(
    project: &ProjectConfig,
    uri: String,
    width: u32,
    height: u32,
    fps: f32,
    inference_active: bool,
) -> Option<ManaBusWorkerConfig> {
    if !inference_active {
        return None;
    }
    let cfg = active_mana_bus_config(project)?;
    Some(ManaBusWorkerConfig {
        uri,
        width,
        height,
        fps,
        node_id: cfg.node_id.clone(),
        subscribe_detections: cfg.subscribe_detections,
        subscribe_poses: cfg.subscribe_poses,
        subscribe_segments: cfg.subscribe_segments,
        poll_ms: cfg.poll_ms,
        stale_after_ms: cfg.stale_after_ms,
        hold_last_ms: cfg.hold_last_ms,
    })
}

fn active_mana_bus_config(project: &ProjectConfig) -> Option<&crate::config::ManaBusConfig> {
    project.engine.mana_bus.as_ref().filter(|cfg| cfg.enabled)
}

fn mana_bus_enabled(project: &ProjectConfig) -> bool {
    active_mana_bus_config(project).is_some()
}

fn has_inference_source(project: &ProjectConfig) -> bool {
    mana_bus_enabled(project)
        || project
            .engine
            .inference
            .as_ref()
            .is_some_and(|inf| inf.model_path.is_some() || inf.model_family.is_some())
}

fn active_source(project: &ProjectConfig) -> Option<ResolvedStreamSource> {
    let streams = project.resolved_streams();
    streams
        .iter()
        .find(|stream| stream.is_active)
        .or_else(|| streams.first())
        .cloned()
}

fn scene_mask_class_ids(
    segmentation: &SceneSegmentation,
    include_classes: &[String],
) -> BTreeSet<usize> {
    if include_classes.is_empty() {
        return (1..segmentation.classes.len()).collect();
    }

    let include = include_classes
        .iter()
        .map(|class| class.trim().to_ascii_lowercase())
        .filter(|class| !class.is_empty())
        .collect::<BTreeSet<_>>();

    segmentation
        .classes
        .iter()
        .enumerate()
        .filter_map(|(idx, label)| {
            include
                .contains(&label.trim().to_ascii_lowercase())
                .then_some(idx)
        })
        .collect()
}

fn scene_mask_render_image(
    segmentation: &SceneSegmentation,
    frame_width: u32,
    frame_height: u32,
    opacity: f32,
    min_confidence: f32,
    class_ids: &BTreeSet<usize>,
) -> Arc<RenderImage> {
    Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(scene_mask_image(
            segmentation,
            frame_width,
            frame_height,
            opacity,
            min_confidence,
            class_ids,
        )),
        1,
    )))
}

fn scene_mask_image(
    segmentation: &SceneSegmentation,
    frame_width: u32,
    frame_height: u32,
    opacity: f32,
    min_confidence: f32,
    class_ids: &BTreeSet<usize>,
) -> RgbaImage {
    let mut image = RgbaImage::from_pixel(frame_width, frame_height, ImageRgba([0, 0, 0, 0]));
    if segmentation.width == 0
        || segmentation.height == 0
        || frame_width == 0
        || frame_height == 0
        || class_ids.is_empty()
    {
        return image;
    }

    let seg_w = segmentation.width as usize;
    let seg_h = segmentation.height as usize;
    let opacity = opacity.clamp(0.0, 1.0);
    let min_confidence = min_confidence.clamp(0.0, 1.0);

    for py in 0..frame_height {
        let seg_y = ((py as f32 / frame_height.max(1) as f32) * seg_h as f32)
            .floor()
            .clamp(0.0, seg_h.saturating_sub(1) as f32) as usize;
        for px in 0..frame_width {
            let seg_x = ((px as f32 / frame_width.max(1) as f32) * seg_w as f32)
                .floor()
                .clamp(0.0, seg_w.saturating_sub(1) as f32) as usize;
            let idx = seg_y * seg_w + seg_x;
            let class_id = segmentation.class_map[idx] as usize;
            if class_id == 0 || !class_ids.contains(&class_id) {
                continue;
            }
            let confidence = segmentation.confidence_map.get(idx).copied().unwrap_or(1.0);
            if confidence < min_confidence {
                continue;
            }
            let color = segmentation.class_color(class_id);
            let alpha = ((color[3] as f32) * opacity * confidence)
                .round()
                .clamp(0.0, 255.0) as u8;
            if alpha == 0 {
                continue;
            }
            image.put_pixel(px, py, ImageRgba([color[0], color[1], color[2], alpha]));
        }
    }

    image
}

fn body_part_mask_render_image(
    segmentation: &BodyPartSegmentation,
    frame_width: u32,
    frame_height: u32,
    opacity: f32,
    min_confidence: f32,
    clip_to_person_bbox: bool,
) -> Arc<RenderImage> {
    Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(body_part_mask_image(
            segmentation,
            frame_width,
            frame_height,
            opacity,
            min_confidence,
            clip_to_person_bbox,
        )),
        1,
    )))
}

fn body_part_mask_image(
    segmentation: &BodyPartSegmentation,
    frame_width: u32,
    frame_height: u32,
    opacity: f32,
    min_confidence: f32,
    clip_to_person_bbox: bool,
) -> RgbaImage {
    let mut image = RgbaImage::from_pixel(frame_width, frame_height, ImageRgba([0, 0, 0, 0]));
    if segmentation.width == 0 || segmentation.height == 0 || frame_width == 0 || frame_height == 0
    {
        return image;
    }

    let (base_x, base_y, base_w, base_h) = segmentation
        .source_rect
        .map(|rect| (rect.x, rect.y, rect.width, rect.height))
        .unwrap_or((0, 0, frame_width, frame_height));
    let x_limit = base_x.saturating_add(base_w).min(frame_width);
    let y_limit = base_y.saturating_add(base_h).min(frame_height);
    if base_x >= x_limit || base_y >= y_limit {
        return image;
    }

    let seg_w = segmentation.width as usize;
    let seg_h = segmentation.height as usize;
    let opacity = opacity.clamp(0.0, 1.0);
    let min_confidence = min_confidence.clamp(0.0, 1.0);
    let mask_bounds = if clip_to_person_bbox {
        segmentation.person_rect.unwrap_or(BodyPartCropRect {
            x: base_x,
            y: base_y,
            width: base_w,
            height: base_h,
        })
    } else {
        BodyPartCropRect {
            x: base_x,
            y: base_y,
            width: base_w,
            height: base_h,
        }
    };
    let draw_x0 = base_x.max(mask_bounds.x).min(frame_width);
    let draw_y0 = base_y.max(mask_bounds.y).min(frame_height);
    let draw_x1 = x_limit
        .min(mask_bounds.x.saturating_add(mask_bounds.width))
        .min(frame_width);
    let draw_y1 = y_limit
        .min(mask_bounds.y.saturating_add(mask_bounds.height))
        .min(frame_height);
    if draw_x0 >= draw_x1 || draw_y0 >= draw_y1 {
        return image;
    }

    for py in draw_y0..draw_y1 {
        let seg_y = (((py - base_y) as f32 / base_h.max(1) as f32) * seg_h as f32)
            .floor()
            .clamp(0.0, seg_h.saturating_sub(1) as f32) as usize;
        for px in draw_x0..draw_x1 {
            let seg_x = (((px - base_x) as f32 / base_w.max(1) as f32) * seg_w as f32)
                .floor()
                .clamp(0.0, seg_w.saturating_sub(1) as f32) as usize;
            let idx = seg_y * seg_w + seg_x;
            let class_id = segmentation.class_map[idx] as usize;
            if class_id == 0 {
                continue;
            }
            let confidence = segmentation.confidence_map.get(idx).copied().unwrap_or(1.0);
            if confidence < min_confidence {
                continue;
            }
            let color = segmentation.class_color(class_id);
            let alpha = ((color[3] as f32) * opacity * confidence)
                .round()
                .clamp(0.0, 255.0) as u8;
            if alpha == 0 {
                continue;
            }
            image.put_pixel(px, py, ImageRgba([color[0], color[1], color[2], alpha]));
        }
    }

    image
}

fn body_part_diagnostic_layer(
    segmentation: &BodyPartSegmentation,
    frame_width: u32,
    frame_height: u32,
) -> Option<CanvasLayer> {
    if frame_width == 0 || frame_height == 0 {
        return None;
    }

    let mut primitives = Vec::new();
    if let Some(crop) = segmentation.source_rect {
        primitives.extend(dashed_rect_primitives(
            "body-parts-crop",
            crop,
            frame_width,
            frame_height,
            ContractRgba {
                r: 255,
                g: 210,
                b: 64,
                a: 230,
            },
            1.5,
        ));
    }
    if let Some(person) = segmentation.person_rect {
        primitives.push(rect_primitive(
            "body-parts-person-bbox",
            person,
            frame_width,
            frame_height,
            ContractRgba {
                r: 64,
                g: 255,
                b: 128,
                a: 220,
            },
            1.25,
        ));
    }

    if primitives.is_empty() {
        return None;
    }

    Some(CanvasLayer {
        id: "body-parts-diagnostics".into(),
        label: "Body parts diagnostics".into(),
        visible: true,
        primitives,
    })
}

fn rect_primitive(
    id: &str,
    rect: BodyPartCropRect,
    frame_width: u32,
    frame_height: u32,
    color: ContractRgba,
    width_px: f32,
) -> OverlayPrimitive {
    OverlayPrimitive::Rect {
        id: id.into(),
        rect: normalized_rect(rect, frame_width, frame_height),
        stroke: StrokeStyle { color, width_px },
        fill: None,
    }
}

fn dashed_rect_primitives(
    id: &str,
    rect: BodyPartCropRect,
    frame_width: u32,
    frame_height: u32,
    color: ContractRgba,
    width_px: f32,
) -> Vec<OverlayPrimitive> {
    let x0 = rect.x as f32;
    let y0 = rect.y as f32;
    let x1 = rect.x.saturating_add(rect.width) as f32;
    let y1 = rect.y.saturating_add(rect.height) as f32;
    let dash = 18.0f32;
    let gap = 10.0f32;
    let mut out = Vec::new();

    add_dashed_edge(
        &mut out,
        id,
        "top",
        x0,
        y0,
        x1,
        y0,
        dash,
        gap,
        frame_width,
        frame_height,
        color,
        width_px,
    );
    add_dashed_edge(
        &mut out,
        id,
        "right",
        x1,
        y0,
        x1,
        y1,
        dash,
        gap,
        frame_width,
        frame_height,
        color,
        width_px,
    );
    add_dashed_edge(
        &mut out,
        id,
        "bottom",
        x1,
        y1,
        x0,
        y1,
        dash,
        gap,
        frame_width,
        frame_height,
        color,
        width_px,
    );
    add_dashed_edge(
        &mut out,
        id,
        "left",
        x0,
        y1,
        x0,
        y0,
        dash,
        gap,
        frame_width,
        frame_height,
        color,
        width_px,
    );
    out
}

#[allow(clippy::too_many_arguments)]
fn add_dashed_edge(
    out: &mut Vec<OverlayPrimitive>,
    id: &str,
    side: &str,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    dash: f32,
    gap: f32,
    frame_width: u32,
    frame_height: u32,
    color: ContractRgba,
    width_px: f32,
) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= f32::EPSILON {
        return;
    }
    let ux = dx / len;
    let uy = dy / len;
    let mut start = 0.0f32;
    let mut idx = 0usize;
    while start < len {
        let end = (start + dash).min(len);
        let p0 = ImagePoint {
            x: ((x0 + ux * start) / frame_width as f32).clamp(0.0, 1.0),
            y: ((y0 + uy * start) / frame_height as f32).clamp(0.0, 1.0),
        };
        let p1 = ImagePoint {
            x: ((x0 + ux * end) / frame_width as f32).clamp(0.0, 1.0),
            y: ((y0 + uy * end) / frame_height as f32).clamp(0.0, 1.0),
        };
        out.push(OverlayPrimitive::Polyline {
            id: format!("{id}-{side}-{idx}"),
            points: vec![p0, p1],
            closed: false,
            stroke: StrokeStyle { color, width_px },
        });
        start += dash + gap;
        idx += 1;
    }
}

fn normalized_rect(
    rect: BodyPartCropRect,
    frame_width: u32,
    frame_height: u32,
) -> robo_contracts::ImageRect {
    robo_contracts::ImageRect {
        min: ImagePoint {
            x: (rect.x as f32 / frame_width.max(1) as f32).clamp(0.0, 1.0),
            y: (rect.y as f32 / frame_height.max(1) as f32).clamp(0.0, 1.0),
        },
        max: ImagePoint {
            x: (rect.x.saturating_add(rect.width) as f32 / frame_width.max(1) as f32)
                .clamp(0.0, 1.0),
            y: (rect.y.saturating_add(rect.height) as f32 / frame_height.max(1) as f32)
                .clamp(0.0, 1.0),
        },
    }
}

fn body_part_polygon_layer(
    polygons: Vec<robo_body_parts::BodyPartPolygon>,
    frame_width: u32,
    frame_height: u32,
    opacity: f32,
) -> Option<CanvasLayer> {
    if polygons.is_empty() || frame_width == 0 || frame_height == 0 {
        return None;
    }

    let opacity = opacity.clamp(0.0, 1.0);
    let primitives = polygons
        .into_iter()
        .enumerate()
        .filter_map(|(idx, polygon)| {
            if polygon.points.len() < 3 {
                return None;
            }
            let points = polygon
                .points
                .iter()
                .map(|point| ImagePoint {
                    x: (point.x / frame_width as f32).clamp(0.0, 1.0),
                    y: (point.y / frame_height as f32).clamp(0.0, 1.0),
                })
                .collect::<Vec<_>>();
            let stroke = rgba_with_opacity(polygon.color, opacity);
            let fill = rgba_with_opacity(polygon.color, opacity * 0.55);
            Some(OverlayPrimitive::Polygon {
                id: format!("body-parts-{}-{idx}", polygon.label),
                points,
                stroke: StrokeStyle {
                    color: stroke,
                    width_px: 1.5,
                },
                fill: Some(FillStyle { color: fill }),
            })
        })
        .collect::<Vec<_>>();

    if primitives.is_empty() {
        return None;
    }

    Some(CanvasLayer {
        id: "body-parts-polygons".into(),
        label: "Body parts polygons".into(),
        visible: true,
        primitives,
    })
}

fn rgba_with_opacity(color: robo_body_parts::BodyPartColor, opacity: f32) -> ContractRgba {
    ContractRgba {
        r: color[0],
        g: color[1],
        b: color[2],
        a: ((color[3] as f32) * opacity.clamp(0.0, 1.0)).round() as u8,
    }
}

fn stream_target_fps(source: Option<&ResolvedStreamSource>, project: &ProjectConfig) -> f32 {
    source
        .and_then(|source| source.preview_fps)
        .unwrap_or_else(|| project.default_preview_fps())
        .max(0.1)
}

fn file_name_from_path(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(path)
        .to_string()
}

fn yolo_seg_canvas_layer(polygons: &[snapshot::YoloSegPolygon]) -> CanvasLayer {
    use robo_contracts::{FillStyle, Rgba, StrokeStyle};

    let class_colors: std::collections::HashMap<&str, (Rgba, Rgba)> = [
        (
            "person",
            (
                Rgba {
                    r: 255,
                    g: 140,
                    b: 40,
                    a: 60,
                },
                Rgba {
                    r: 255,
                    g: 160,
                    b: 60,
                    a: 180,
                },
            ),
        ),
        (
            "bed",
            (
                Rgba {
                    r: 40,
                    g: 120,
                    b: 255,
                    a: 70,
                },
                Rgba {
                    r: 60,
                    g: 150,
                    b: 255,
                    a: 180,
                },
            ),
        ),
        (
            "chair",
            (
                Rgba {
                    r: 40,
                    g: 200,
                    b: 100,
                    a: 70,
                },
                Rgba {
                    r: 50,
                    g: 220,
                    b: 120,
                    a: 180,
                },
            ),
        ),
    ]
    .iter()
    .cloned()
    .collect();

    let mut primitives = Vec::new();
    for poly in polygons {
        let (fill_color, stroke_color) = class_colors
            .get(poly.class_label.as_str())
            .copied()
            .unwrap_or_else(|| {
                (
                    Rgba {
                        r: 128,
                        g: 128,
                        b: 128,
                        a: 60,
                    },
                    Rgba {
                        r: 160,
                        g: 160,
                        b: 160,
                        a: 180,
                    },
                )
            });

        if poly.points.len() >= 3 {
            primitives.push(OverlayPrimitive::Polygon {
                id: format!(
                    "yolo-seg-{}-{:x}",
                    poly.class_label,
                    (poly.confidence * 1000.0) as u32
                ),
                points: poly.points.clone(),
                stroke: StrokeStyle {
                    color: stroke_color,
                    width_px: 1.2,
                },
                fill: Some(FillStyle { color: fill_color }),
            });
        }
    }

    CanvasLayer {
        id: "yolo-seg".into(),
        label: "YOLO segmentation".into(),
        visible: true,
        primitives,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use robo_body_parts::BodyPartCropRect;

    fn project_from_toml(toml: &str) -> ProjectConfig {
        toml::from_str(toml).unwrap()
    }

    fn infer_config_for(
        project: &ProjectConfig,
        inference_active: bool,
        body_parts_requested: bool,
    ) -> Option<InferWorkerConfig> {
        infer_worker_config_from_project(
            project,
            "simulated".into(),
            640,
            480,
            6.0,
            inference_active,
            body_parts_requested,
        )
    }

    fn mana_bus_config_for(
        project: &ProjectConfig,
        inference_active: bool,
    ) -> Option<ManaBusWorkerConfig> {
        mana_bus_worker_config_from_project(
            project,
            "simulated".into(),
            640,
            480,
            6.0,
            inference_active,
        )
    }

    #[test]
    fn infer_worker_config_requires_active_inference() {
        let project = project_from_toml(
            r#"
            [engine.inference]
            model_path = "models/yolo.onnx"
            "#,
        );

        assert!(infer_config_for(&project, false, false).is_none());
    }

    #[test]
    fn mana_bus_worker_config_takes_precedence_over_local_inference() {
        let project = project_from_toml(
            r#"
            [engine.mana_bus]
            enabled = true
            node_id = "cam_north"

            [engine.inference]
            model_path = "models/yolo.onnx"
            "#,
        );

        let bus_config = mana_bus_config_for(&project, true).unwrap();

        assert_eq!(bus_config.node_id, "cam_north");
        assert_eq!(bus_config.hold_last_ms, 2000);
        assert!(infer_config_for(&project, true, false).is_none());
    }

    #[test]
    fn mana_bus_worker_config_requires_active_inference_toggle() {
        let project = project_from_toml(
            r#"
            [engine.mana_bus]
            enabled = true
            "#,
        );

        assert!(mana_bus_config_for(&project, false).is_none());
    }

    #[test]
    fn infer_worker_config_omits_scene_when_disabled() {
        let project = project_from_toml(
            r#"
            [engine.inference]
            model_path = "models/yolo.onnx"

            [engine.inference.scene]
            enabled = false
            "#,
        );

        let config = infer_config_for(&project, true, false).unwrap();

        assert!(config.scene.is_none());
    }

    #[test]
    fn infer_worker_config_includes_scene_when_enabled() {
        let project = project_from_toml(
            r#"
            [engine.inference]
            model_path = "models/yolo.onnx"

            [engine.inference.scene]
            enabled = true
            "#,
        );

        let config = infer_config_for(&project, true, false).unwrap();

        assert!(config.scene.is_some());
    }

    #[test]
    fn infer_worker_config_omits_body_parts_until_runtime_requested() {
        let project = project_from_toml(
            r#"
            [engine.inference]
            model_path = "models/yolo.onnx"

            [engine.inference.body_parts]
            enabled = true
            "#,
        );

        let config = infer_config_for(&project, true, false).unwrap();

        assert!(config.body_parts.is_none());
    }

    #[test]
    fn infer_worker_config_includes_body_parts_when_runtime_requested() {
        let project = project_from_toml(
            r#"
            [engine.inference]
            model_path = "models/yolo.onnx"

            [engine.inference.body_parts]
            enabled = true
            "#,
        );

        let config = infer_config_for(&project, true, true).unwrap();

        assert!(config.body_parts.is_some());
    }

    #[test]
    fn body_part_mask_image_remaps_crop_to_frame() {
        let segmentation = BodyPartSegmentation {
            width: 2,
            height: 2,
            class_map: vec![0, 1, 0, 0],
            confidence_map: vec![1.0; 4],
            classes: vec!["background".into(), "face".into()],
            colors: vec![[0, 0, 0, 255], [255, 0, 0, 255]],
            source_rect: Some(BodyPartCropRect {
                x: 10,
                y: 20,
                width: 20,
                height: 20,
            }),
            person_rect: None,
        };

        let mask = body_part_mask_image(&segmentation, 64, 64, 0.5, 0.5, true);

        assert_eq!(mask.get_pixel(25, 25).0, [255, 0, 0, 128]);
        assert_eq!(mask.get_pixel(5, 5).0, [0, 0, 0, 0]);
    }

    #[test]
    fn scene_mask_image_filters_classes_and_confidence() {
        let segmentation = SceneSegmentation {
            width: 2,
            height: 2,
            class_map: vec![1, 2, 3, 0],
            confidence_map: vec![1.0, 0.2, 1.0, 1.0],
            classes: vec![
                "other".into(),
                "floor".into(),
                "chair".into(),
                "wall".into(),
            ],
            colors: vec![
                [0, 0, 0, 255],
                [0, 128, 0, 255],
                [128, 0, 128, 255],
                [128, 0, 0, 255],
            ],
        };

        let class_ids = scene_mask_class_ids(&segmentation, &["floor".into(), "chair".into()]);
        let mask = scene_mask_image(&segmentation, 4, 4, 0.5, 0.5, &class_ids);

        assert_eq!(mask.get_pixel(1, 1).0, [0, 128, 0, 128]);
        assert_eq!(mask.get_pixel(3, 1).0, [0, 0, 0, 0]);
        assert_eq!(mask.get_pixel(1, 3).0, [0, 0, 0, 0]);
    }
}
