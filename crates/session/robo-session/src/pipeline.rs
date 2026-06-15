use std::sync::Arc;
use std::time::Instant;

use image::RgbaImage;
use robo_config::EngineConfig;
use robo_contracts::{CanvasLayer, Detection2D, DetectionSet, GeometryEvaluation, GeometryRule};

// ── Frame context ──

/// Mutable context that flows through pipeline stages.
#[allow(dead_code)]
pub struct FrameContext {
    pub frame: Arc<RgbaImage>,
    pub width: u32,
    pub height: u32,
    pub source_frame_id: u64,
    pub detections: Vec<Detection2D>,
    pub received_at: Instant,
    /// Populated by `GeometryStage` when geometry evaluation runs.
    pub geometry_evaluations: Vec<GeometryEvaluation>,
}

// ── Pipeline stage trait ──

/// A processing stage in the frame pipeline.
///
/// Each stage can inspect or enrich the `FrameContext`.
/// Return `true` to continue to the next stage, `false` to stop the pipeline.
pub trait PipelineStage: Send + 'static {
    fn name(&self) -> &'static str;

    /// Process this frame. Return `true` to continue.
    fn process(&mut self, _ctx: &mut FrameContext) -> bool {
        true
    }
}

// ── Stream presenter trait ──

/// Converts a raw BGRA frame into a renderable output.
pub trait StreamPresenter: Send + 'static {
    type Output: Send + Clone;

    fn present_bgra(&self, frame: Arc<RgbaImage>) -> (Self::Output, f32);
}

// ── Worker config ──

/// Configuration for the inference worker thread.
#[derive(Debug, Clone)]
pub struct InferWorkerConfig {
    pub uri: String,
    pub model_path: Option<String>,
    pub model_family: Option<String>,
    pub model_size: String,
    pub model_task: String,
    pub use_int8: bool,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    pub confidence: f32,
    pub keypoint_confidence: f32,
    pub nms_iou: f32,
    pub infer_every_n_frames: u32,
    pub body_parts_infer_every: u32,
    pub scene_infer_every: u32,
    pub yolo_seg_infer_every: u32,
    pub yolo_crop_tracking: bool,
    pub yolo_crop_full_every: u32,
    pub yolo_crop_padding_pct: f32,
    pub body_parts: Option<robo_config::BodyPartsInferenceConfig>,
    pub scene: Option<robo_config::SceneInferenceConfig>,
    pub yolo_seg: Option<robo_config::YoloSegConfig>,
}

/// Describes which background worker to spawn for frame capture.
#[allow(dead_code)]
pub enum WorkerConfig {
    /// Capture raw frames only, no inference.
    Source {
        uri: String,
        width: u32,
        height: u32,
        fps: f32,
    },
    /// Capture + run ONNX inference in the worker thread.
    Infer(InferWorkerConfig),
}

impl WorkerConfig {
    pub fn uri(&self) -> &str {
        match self {
            WorkerConfig::Source { uri, .. } => uri,
            WorkerConfig::Infer(cfg) => &cfg.uri,
        }
    }

    #[allow(dead_code)]
    pub fn decode_size(&self) -> (u32, u32) {
        match self {
            WorkerConfig::Source { width, height, .. } => (*width, *height),
            WorkerConfig::Infer(cfg) => (cfg.width, cfg.height),
        }
    }
}

// ── Frame output ──

/// Output produced by the pipeline after all stages run.
pub struct FrameOutput<O> {
    pub render_image: Option<O>,
    pub render_image_build_ms: Option<f32>,
    pub frame_size: (u32, u32),
}

// ── Pipeline ──

/// Orchestrates frame processing through a sequence of stages.
///
/// Generic over `O`, the output type of the [`StreamPresenter`].
pub struct Pipeline<O: Send + Clone = Arc<RgbaImage>> {
    session_bridge: crate::SessionBridge,
    engine: EngineConfig,
    presenter: Box<dyn StreamPresenter<Output = O>>,
    stages: Vec<Box<dyn PipelineStage>>,
    detection_count: usize,
    person_count: usize,
    latest_detections: Vec<Detection2D>,
    body_parts_requested: bool,
}

impl<O: Send + Clone + 'static> Pipeline<O> {
    pub fn new(config: &EngineConfig, presenter: Box<dyn StreamPresenter<Output = O>>) -> Self {
        Self {
            session_bridge: crate::SessionBridge::new(),
            engine: config.clone(),
            presenter,
            stages: Vec::new(),
            detection_count: 0,
            person_count: 0,
            latest_detections: Vec::new(),
            body_parts_requested: false,
        }
    }

    pub fn bind_stream(
        &mut self,
        source_id: &str,
        label: &str,
        uri: &str,
        geometry_rules: Vec<GeometryRule>,
    ) {
        self.session_bridge
            .bind_stream(source_id, label, uri, geometry_rules);
    }

    pub fn worker_config(&self, uri: String, width: u32, height: u32, fps: f32) -> WorkerConfig {
        if let Some(ref inf) = self.engine.inference {
            if inf.model_path.is_some() || inf.model_family.is_some() {
                return WorkerConfig::Infer(InferWorkerConfig {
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
                        .filter(|cfg| cfg.enabled && self.body_parts_requested),
                    scene: inf.scene.clone().filter(|cfg| cfg.enabled),
                    yolo_seg: inf.yolo_seg.clone().filter(|cfg| cfg.enabled),
                });
            }
        }
        WorkerConfig::Source {
            uri,
            width,
            height,
            fps,
        }
    }

    #[allow(dead_code)]
    pub fn add_stage(&mut self, stage: Box<dyn PipelineStage>) {
        self.stages.push(stage);
    }

    /// Create and add stages based on the engine config.
    ///
    /// Currently creates a [`GeometryStage`] when `engine.geometry` is
    /// enabled and has zones defined.
    pub fn configure_from_engine(&mut self, source_id: &str) {
        self.stages.clear();
        if let Some(ref geo) = self.engine.geometry {
            if geo.enabled && !geo.zones.is_empty() {
                let stream_id = robo_config::stream_id_from_config_id(source_id);
                let mut stage = GeometryStage::new(stream_id);
                let rules: Vec<GeometryRule> =
                    geo.zones.iter().map(|z| z.to_geometry_rule()).collect();
                let _ = stage.set_rules(rules);
                self.add_stage(Box::new(stage));
            }
        }
    }

    #[allow(dead_code)]
    pub fn stage_count(&self) -> usize {
        self.stages.len()
    }

    #[allow(dead_code)]
    pub fn revision(&self) -> u64 {
        self.session_bridge.revision()
    }

    #[allow(dead_code)]
    pub fn layers(&self) -> Vec<CanvasLayer> {
        self.session_bridge.layers()
    }

    #[allow(dead_code)]
    pub fn detection_count(&self) -> usize {
        self.detection_count
    }

    #[allow(dead_code)]
    pub fn person_count(&self) -> usize {
        self.person_count
    }

    pub fn set_class_visibility(&mut self, class_label: &str, visible: bool) {
        self.session_bridge
            .set_class_visibility(class_label, visible);
    }

    pub fn body_parts_requested(&self) -> bool {
        self.body_parts_requested
    }

    pub fn set_body_parts_requested(&mut self, requested: bool) {
        self.body_parts_requested = requested;
    }

    pub fn latest_detections(&self) -> &[Detection2D] {
        &self.latest_detections
    }

    #[allow(dead_code)]
    pub fn geometry_evaluations(&self) -> Vec<GeometryEvaluation> {
        self.session_bridge.geometry_evaluations().to_vec()
    }

    pub fn process_frame(
        &mut self,
        frame: Arc<RgbaImage>,
        width: u32,
        height: u32,
        source_frame_id: u64,
        detections: Vec<Detection2D>,
        received_at: Instant,
    ) -> FrameOutput<O> {
        self.person_count = detections
            .iter()
            .filter(|d| d.class_label.contains("person") || d.class_label == "person")
            .count();
        self.latest_detections = detections.clone();

        let dets_for_session = if detections.is_empty() {
            None
        } else {
            Some(detections.clone())
        };
        self.detection_count =
            self.session_bridge
                .publish_frame(width, height, source_frame_id, dets_for_session);

        let mut ctx = FrameContext {
            frame: frame.clone(),
            width,
            height,
            source_frame_id,
            detections,
            received_at,
            geometry_evaluations: Vec::new(),
        };
        for stage in &mut self.stages {
            if !stage.process(&mut ctx) {
                break;
            }
        }

        if !ctx.geometry_evaluations.is_empty() {
            self.session_bridge
                .append_geometry_evaluations(std::mem::take(&mut ctx.geometry_evaluations));
        }

        let (render_image, build_ms) = self.presenter.present_bgra(ctx.frame);

        FrameOutput {
            render_image: Some(render_image),
            render_image_build_ms: Some(build_ms),
            frame_size: (width, height),
        }
    }
}

// ── FrameContext accessor traits (Role Interfaces) ──
//
// Each trait represents a *role* that a stage plays. A stage should only
// import the traits it actually uses. This prevents god-object drift and
// auto-documents stage dependencies.

/// Stages that need the raw image buffer and dimensions.
pub trait HasFrame {
    fn image(&self) -> &Arc<RgbaImage>;
    fn image_dims(&self) -> (u32, u32);
}

/// Stages that consume or produce detection data.
pub trait HasDetections {
    fn detections(&self) -> &[Detection2D];
    fn detections_mut(&mut self) -> &mut Vec<Detection2D>;
}

/// Stages that produce geometry evaluation results.
pub trait HasGeometryEvaluations {
    fn geometry_evaluations(&self) -> &[GeometryEvaluation];
    fn push_geometry(&mut self, eval: GeometryEvaluation);
}

/// Stages that need frame identity and timing.
pub trait HasFrameMeta {
    fn source_frame_id(&self) -> u64;
    fn received_at(&self) -> Instant;
}

impl HasFrame for FrameContext {
    fn image(&self) -> &Arc<RgbaImage> {
        &self.frame
    }
    fn image_dims(&self) -> (u32, u32) {
        (self.width, self.height)
    }
}

impl HasDetections for FrameContext {
    fn detections(&self) -> &[Detection2D] {
        &self.detections
    }
    fn detections_mut(&mut self) -> &mut Vec<Detection2D> {
        &mut self.detections
    }
}

impl HasGeometryEvaluations for FrameContext {
    fn geometry_evaluations(&self) -> &[GeometryEvaluation] {
        &self.geometry_evaluations
    }
    fn push_geometry(&mut self, eval: GeometryEvaluation) {
        self.geometry_evaluations.push(eval);
    }
}

impl HasFrameMeta for FrameContext {
    fn source_frame_id(&self) -> u64 {
        self.source_frame_id
    }
    fn received_at(&self) -> Instant {
        self.received_at
    }
}

// ── Geometry stage ──

use robo_contracts::{FrameId, GeometryCommand, ModelId, Revision, RuleSet, StreamId};
use robo_geometry_engine::GeometryEngine;

/// Evaluates detections against configured geometry zones.
///
/// Apply zone rules via [`set_rules`](GeometryStage::set_rules) before
/// adding the stage to the pipeline.
pub struct GeometryStage {
    engine: GeometryEngine,
}

impl GeometryStage {
    pub fn new(stream_id: StreamId) -> Self {
        Self {
            engine: GeometryEngine::new(stream_id),
        }
    }

    pub fn set_rules(
        &mut self,
        rules: Vec<GeometryRule>,
    ) -> Result<(), robo_contracts::ContractError> {
        let stream_id = self.engine.rules().stream_id;
        self.engine.apply(GeometryCommand::SetRuleSet(RuleSet {
            stream_id,
            revision: Revision::ZERO,
            rules,
        }))?;
        Ok(())
    }
}

impl PipelineStage for GeometryStage {
    fn name(&self) -> &'static str {
        "geometry"
    }

    fn process(&mut self, ctx: &mut FrameContext) -> bool {
        let stream_id = self.engine.rules().stream_id;
        let det_set = DetectionSet {
            stream_id,
            frame_id: FrameId(ctx.source_frame_id()),
            model_id: ModelId::new(),
            detections: ctx.detections().to_vec(),
        };
        let evaluation = self.engine.evaluate(&det_set);
        ctx.push_geometry(evaluation);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn make_test_frame(w: u32, h: u32) -> Arc<RgbaImage> {
        Arc::new(RgbaImage::new(w, h))
    }

    // ── Stage tests ──

    #[test]
    fn stage_receives_context() {
        let detections_out: Arc<Mutex<Vec<Detection2D>>> = Arc::new(Mutex::new(Vec::new()));

        struct ContextCheckStage {
            out: Arc<Mutex<Vec<Detection2D>>>,
        }
        impl PipelineStage for ContextCheckStage {
            fn name(&self) -> &'static str {
                "context_check"
            }
            fn process(&mut self, ctx: &mut FrameContext) -> bool {
                *self.out.lock().unwrap() = ctx.detections.clone();
                true
            }
        }

        let mut stage = ContextCheckStage {
            out: detections_out.clone(),
        };

        let mut ctx = FrameContext {
            frame: make_test_frame(100, 100),
            width: 100,
            height: 100,
            source_frame_id: 42,
            detections: vec![Detection2D {
                id: robo_contracts::DetectionId::new(),
                class_label: "person".into(),
                confidence: 0.95,
                bbox: robo_contracts::ImageRect {
                    min: robo_contracts::ImagePoint { x: 0.1, y: 0.1 },
                    max: robo_contracts::ImagePoint { x: 0.5, y: 0.5 },
                },
                keypoints: Vec::new(),
            }],
            received_at: Instant::now(),
            geometry_evaluations: Vec::new(),
        };

        assert!(stage.process(&mut ctx));
        let captured = detections_out.lock().unwrap();
        assert_eq!(captured.len(), 1);
        assert_eq!(captured[0].class_label, "person");
        assert!((captured[0].confidence - 0.95).abs() < 0.001);
    }

    #[test]
    fn stage_can_stop_chain() {
        struct StopStage;
        impl PipelineStage for StopStage {
            fn name(&self) -> &'static str {
                "stop"
            }
            fn process(&mut self, _ctx: &mut FrameContext) -> bool {
                false
            }
        }

        let mut stage = StopStage;
        let mut ctx = FrameContext {
            frame: make_test_frame(10, 10),
            width: 10,
            height: 10,
            source_frame_id: 1,
            detections: Vec::new(),
            received_at: Instant::now(),
            geometry_evaluations: Vec::new(),
        };

        assert!(!stage.process(&mut ctx));
    }

    #[test]
    fn default_stage_passes_through() {
        struct PassStage;
        impl PipelineStage for PassStage {
            fn name(&self) -> &'static str {
                "pass"
            }
        }

        let mut stage = PassStage;
        let mut ctx = FrameContext {
            frame: make_test_frame(10, 10),
            width: 10,
            height: 10,
            source_frame_id: 1,
            detections: Vec::new(),
            received_at: Instant::now(),
            geometry_evaluations: Vec::new(),
        };

        assert!(stage.process(&mut ctx));
    }

    #[test]
    fn worker_config_source_has_uri() {
        let config = WorkerConfig::Source {
            uri: "rtsp://cam".into(),
            width: 640,
            height: 480,
            fps: 6.0,
        };
        assert_eq!(config.uri(), "rtsp://cam");
        assert_eq!(config.decode_size(), (640, 480));
    }

    #[test]
    fn worker_config_infer_has_uri() {
        let config = WorkerConfig::Infer(InferWorkerConfig {
            uri: "rtsp://cam".into(),
            model_path: Some("model.onnx".into()),
            model_family: None,
            model_size: "n".into(),
            model_task: "pose".into(),
            use_int8: false,
            width: 1280,
            height: 720,
            fps: 5.0,
            confidence: 0.5,
            keypoint_confidence: 0.3,
            nms_iou: 0.7,
            infer_every_n_frames: 1,
            body_parts_infer_every: 6,
            scene_infer_every: 6,
            yolo_crop_tracking: false,
            yolo_crop_full_every: 30,
            yolo_crop_padding_pct: 0.25,
            yolo_seg_infer_every: 5,
            body_parts: None,
            scene: None,
            yolo_seg: None,
        });
        assert_eq!(config.uri(), "rtsp://cam");
        assert_eq!(config.decode_size(), (1280, 720));
    }

    fn engine_with_optional_segmentation(
        scene_enabled: bool,
        body_parts_enabled: bool,
    ) -> EngineConfig {
        EngineConfig {
            inference: Some(robo_config::InferenceConfig {
                model_path: Some("models/yolo.onnx".into()),
                body_parts: Some(robo_config::BodyPartsInferenceConfig {
                    enabled: body_parts_enabled,
                    ..Default::default()
                }),
                scene: Some(robo_config::SceneInferenceConfig {
                    enabled: scene_enabled,
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn infer_worker_config_for(engine: EngineConfig) -> InferWorkerConfig {
        let pipeline: Pipeline<Vec<u8>> = Pipeline::new(&engine, Box::new(MockPresenter));
        match pipeline.worker_config("simulated".into(), 640, 480, 6.0) {
            WorkerConfig::Infer(config) => config,
            WorkerConfig::Source { .. } => panic!("expected infer worker config"),
        }
    }

    #[test]
    fn worker_config_omits_scene_when_disabled() {
        let config = infer_worker_config_for(engine_with_optional_segmentation(false, false));

        assert!(config.scene.is_none());
    }

    #[test]
    fn worker_config_includes_scene_when_enabled() {
        let config = infer_worker_config_for(engine_with_optional_segmentation(true, false));

        assert!(config.scene.is_some());
    }

    #[test]
    fn worker_config_omits_body_parts_until_runtime_requested() {
        let engine = engine_with_optional_segmentation(false, true);
        let pipeline: Pipeline<Vec<u8>> = Pipeline::new(&engine, Box::new(MockPresenter));
        let config = match pipeline.worker_config("simulated".into(), 640, 480, 6.0) {
            WorkerConfig::Infer(config) => config,
            WorkerConfig::Source { .. } => panic!("expected infer worker config"),
        };

        assert!(!pipeline.body_parts_requested());
        assert!(config.body_parts.is_none());
    }

    #[test]
    fn worker_config_includes_body_parts_when_runtime_requested() {
        let engine = engine_with_optional_segmentation(false, true);
        let mut pipeline: Pipeline<Vec<u8>> = Pipeline::new(&engine, Box::new(MockPresenter));
        pipeline.set_body_parts_requested(true);
        let config = match pipeline.worker_config("simulated".into(), 640, 480, 6.0) {
            WorkerConfig::Infer(config) => config,
            WorkerConfig::Source { .. } => panic!("expected infer worker config"),
        };

        assert!(pipeline.body_parts_requested());
        assert!(config.body_parts.is_some());
    }

    // ── Pipeline tests (headless, mock presenter) ──

    struct MockPresenter;
    impl StreamPresenter for MockPresenter {
        type Output = Vec<u8>;
        fn present_bgra(&self, _frame: Arc<RgbaImage>) -> (Vec<u8>, f32) {
            (vec![1, 2, 3], 1.5)
        }
    }

    #[test]
    fn headless_pipeline_runs_stages() {
        use std::sync::atomic::{AtomicBool, Ordering};

        static STAGE_RAN: AtomicBool = AtomicBool::new(false);

        struct TestStage;
        impl PipelineStage for TestStage {
            fn name(&self) -> &'static str {
                "test"
            }
            fn process(&mut self, _ctx: &mut FrameContext) -> bool {
                STAGE_RAN.store(true, Ordering::SeqCst);
                true
            }
        }

        let config = EngineConfig::default();
        let mut pipeline: Pipeline<Vec<u8>> = Pipeline::new(&config, Box::new(MockPresenter));
        pipeline.add_stage(Box::new(TestStage));

        let frame = make_test_frame(100, 100);
        let output = pipeline.process_frame(frame, 100, 100, 1, Vec::new(), Instant::now());

        assert!(STAGE_RAN.load(Ordering::SeqCst));
        assert_eq!(output.frame_size, (100, 100));
        assert_eq!(output.render_image, Some(vec![1, 2, 3]));
        assert_eq!(output.render_image_build_ms, Some(1.5));
    }

    #[test]
    fn headless_pipeline_default_output_type_is_rgba_image() {
        // Pipeline<Arc<RgbaImage>> is the default
        let config = EngineConfig::default();
        let mut pipeline = Pipeline::new(&config, Box::new(MockPresenter));

        let frame = make_test_frame(640, 480);
        let output = pipeline.process_frame(frame, 640, 480, 1, Vec::new(), Instant::now());

        assert_eq!(output.frame_size, (640, 480));
        assert!(output.render_image.is_some());
    }

    // ── Geometry stage tests ──

    #[test]
    fn geometry_stage_evaluates_detection_inside_zone() {
        use robo_contracts::ImagePoint;

        let stream_id = StreamId::new();
        let mut stage = GeometryStage::new(stream_id);

        let zone = GeometryRule::Zone(robo_contracts::ZonePolygon {
            id: robo_contracts::RuleId::new(),
            label: "test-zone".into(),
            vertices: vec![
                ImagePoint { x: 0.0, y: 0.0 },
                ImagePoint { x: 1.0, y: 0.0 },
                ImagePoint { x: 1.0, y: 1.0 },
                ImagePoint { x: 0.0, y: 1.0 },
            ],
            enabled: true,
            style: robo_contracts::RuleStyle::default(),
        });
        stage.set_rules(vec![zone]).unwrap();

        let mut ctx = FrameContext {
            frame: make_test_frame(100, 100),
            width: 100,
            height: 100,
            source_frame_id: 1,
            detections: vec![Detection2D {
                id: robo_contracts::DetectionId::new(),
                class_label: "person".into(),
                confidence: 0.9,
                bbox: robo_contracts::ImageRect {
                    min: ImagePoint { x: 0.4, y: 0.4 },
                    max: ImagePoint { x: 0.6, y: 0.6 },
                },
                keypoints: Vec::new(),
            }],
            received_at: Instant::now(),
            geometry_evaluations: Vec::new(),
        };

        assert!(stage.process(&mut ctx));
        assert_eq!(ctx.geometry_evaluations.len(), 1);
        assert_eq!(ctx.geometry_evaluations[0].hits.len(), 1);
        assert_eq!(ctx.geometry_evaluations[0].hits[0].subject, "person");
        assert!((ctx.geometry_evaluations[0].hits[0].confidence - 0.9).abs() < 0.001);
    }

    #[test]
    fn geometry_stage_does_not_hit_detection_outside_zone() {
        use robo_contracts::ImagePoint;

        let stream_id = StreamId::new();
        let mut stage = GeometryStage::new(stream_id);

        // Small zone in the top-left corner
        let zone = GeometryRule::Zone(robo_contracts::ZonePolygon {
            id: robo_contracts::RuleId::new(),
            label: "corner".into(),
            vertices: vec![
                ImagePoint { x: 0.0, y: 0.0 },
                ImagePoint { x: 0.2, y: 0.0 },
                ImagePoint { x: 0.2, y: 0.2 },
                ImagePoint { x: 0.0, y: 0.2 },
            ],
            enabled: true,
            style: robo_contracts::RuleStyle::default(),
        });
        stage.set_rules(vec![zone]).unwrap();

        // Detection in the bottom-right corner — far from the zone
        let mut ctx = FrameContext {
            frame: make_test_frame(100, 100),
            width: 100,
            height: 100,
            source_frame_id: 1,
            detections: vec![Detection2D {
                id: robo_contracts::DetectionId::new(),
                class_label: "person".into(),
                confidence: 0.9,
                bbox: robo_contracts::ImageRect {
                    min: ImagePoint { x: 0.8, y: 0.8 },
                    max: ImagePoint { x: 0.9, y: 0.9 },
                },
                keypoints: Vec::new(),
            }],
            received_at: Instant::now(),
            geometry_evaluations: Vec::new(),
        };

        assert!(stage.process(&mut ctx));
        assert_eq!(ctx.geometry_evaluations.len(), 1);
        assert_eq!(ctx.geometry_evaluations[0].hits.len(), 0);
    }

    #[test]
    fn configure_from_engine_adds_geometry_stage() {
        use robo_config::{GeometryStageConfig, ZoneDef};

        let config = EngineConfig {
            geometry: Some(GeometryStageConfig {
                enabled: true,
                zones: vec![ZoneDef {
                    id: "door".into(),
                    label: "Door".into(),
                    vertices: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                    enabled: true,
                }],
            }),
            ..EngineConfig::default()
        };

        let mut pipeline: Pipeline<Vec<u8>> = Pipeline::new(&config, Box::new(MockPresenter));
        pipeline.configure_from_engine("test-cam");

        let frame = make_test_frame(100, 100);
        let output = pipeline.process_frame(frame, 100, 100, 1, Vec::new(), Instant::now());

        assert_eq!(output.frame_size, (100, 100));
    }

    #[test]
    fn configure_from_engine_rebuilds_stages_without_duplicates() {
        use robo_config::{GeometryStageConfig, ZoneDef};

        let config = EngineConfig {
            geometry: Some(GeometryStageConfig {
                enabled: true,
                zones: vec![ZoneDef {
                    id: "door".into(),
                    label: "Door".into(),
                    vertices: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                    enabled: true,
                }],
            }),
            ..EngineConfig::default()
        };

        let mut pipeline: Pipeline<Vec<u8>> = Pipeline::new(&config, Box::new(MockPresenter));
        pipeline.configure_from_engine("test-cam");
        pipeline.configure_from_engine("test-cam");

        assert_eq!(pipeline.stage_count(), 1);
    }
}
