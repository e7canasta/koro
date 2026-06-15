use std::sync::Arc;
use std::time::Instant;

use gpui::RenderImage;
use image::RgbaImage;
use robo_body_parts::{BodyPartGridCell, BodyPartSegmentation};
pub use robo_contracts::StreamRunState;
use robo_contracts::{CanvasLayer, Detection2D, GeometryEvaluation, ImagePoint, ImageRect};
use robo_scene_seg::SceneSegmentation;

use crate::config::ResolvedStreamSource;

#[derive(Clone)]
pub struct DetectionInfo {
    pub detection_id: String,
    pub class_label: String,
    pub confidence: f32,
    pub bbox: ImageRect,
    pub keypoints: Vec<KeypointInfo>,
}

impl DetectionInfo {
    /// Stable spatial key: `"class_label:cx_bin,cy_bin"`.
    /// Bins the bbox center into an 8×8 grid so the same object
    /// in roughly the same position keeps its identity across frames,
    /// preserving expand/collapse and freshness tracking.
    fn stable_key(class_label: &str, bbox: ImageRect) -> String {
        let cx = ((bbox.min.x + bbox.max.x) * 4.0) as u8; // center * 8 / 2
        let cy = ((bbox.min.y + bbox.max.y) * 4.0) as u8;
        format!("{}:{},{}", class_label, cx, cy)
    }
}

#[derive(Clone)]
pub struct KeypointInfo {
    pub label: String,
    pub x: f32,
    pub y: f32,
    pub confidence: f32,
}

impl From<&Detection2D> for DetectionInfo {
    fn from(d: &Detection2D) -> Self {
        Self {
            detection_id: DetectionInfo::stable_key(&d.class_label, d.bbox),
            class_label: d.class_label.clone(),
            confidence: d.confidence,
            bbox: d.bbox,
            keypoints: d
                .keypoints
                .iter()
                .map(|kp| KeypointInfo {
                    label: kp.label.clone(),
                    x: kp.point.x,
                    y: kp.point.y,
                    confidence: kp.confidence,
                })
                .collect(),
        }
    }
}

#[derive(Clone)]
pub struct StreamSnapshot {
    pub source: Option<ResolvedStreamSource>,
    pub state: StreamRunState,
    pub latest_frame: Option<Arc<RenderImage>>,
    pub scene_mask: Option<Arc<RenderImage>>,
    pub body_parts_mask: Option<Arc<RenderImage>>,
    pub frame_size: Option<(u32, u32)>,
    pub frame_count: u64,
    pub source_frame_count: u64,
    pub dropped_frame_count: u64,
    pub target_fps: f32,
    pub observed_fps: f32,
    pub delivery_latency_ms: Option<f32>,
    pub render_image_build_ms: Option<f32>,
    pub canvas_revision: Option<u64>,
    pub canvas_layers: Vec<CanvasLayer>,
    #[allow(dead_code)]
    pub geometry_evaluations: Vec<GeometryEvaluation>,
    pub message: String,
    pub inference_active: bool,
    pub inference_model_name: Option<String>,
    pub inference_can_start: bool,
    pub scene_active: bool,
    pub scene_available: bool,
    pub scene_model_name: Option<String>,
    pub scene_mask_active: bool,
    pub scene_class_count: usize,
    pub body_parts_available: bool,
    pub body_parts_requested: bool,
    pub body_parts_active: bool,
    pub body_parts_model_name: Option<String>,
    pub body_parts_mask_active: bool,
    pub body_parts_cell_count: usize,
    pub body_parts_polygon_count: usize,
    pub body_parts_cell_size_px: Option<u32>,
    pub body_parts_opacity: f32,
    pub body_part_cells: Vec<BodyPartGridCell>,
    pub yolo_seg_polygons: Option<Vec<YoloSegPolygon>>,
    pub detection_count: usize,
    pub person_count: usize,
    pub detections: Vec<DetectionInfo>,
}

impl StreamSnapshot {
    pub fn can_start(&self) -> bool {
        matches!(
            self.state,
            StreamRunState::Configured | StreamRunState::Error
        ) && self
            .source
            .as_ref()
            .is_some_and(|source| source.resolved_uri.is_some())
    }

    pub fn can_stop(&self) -> bool {
        matches!(
            self.state,
            StreamRunState::Starting | StreamRunState::Live | StreamRunState::Stopping
        )
    }
}

#[derive(Debug, Clone)]
pub(crate) struct YoloSegPolygon {
    pub class_label: String,
    pub confidence: f32,
    /// Normalized [0,1] polygon vertices from masks.xyn()
    pub points: Vec<ImagePoint>,
}

#[derive(Debug, Clone)]
pub(crate) struct StreamFrame {
    pub source_frame_id: u64,
    pub received_at: Instant,
    pub frame: Arc<RgbaImage>,
    pub detections: Vec<Detection2D>,
    pub body_parts: Option<Arc<BodyPartSegmentation>>,
    pub scene: Option<Arc<SceneSegmentation>>,
    pub yolo_seg: Option<Arc<Vec<YoloSegPolygon>>>,
}

#[derive(Clone)]
pub(crate) enum StreamSignal {
    Connected,
    Frame(StreamFrame),
    Error(String),
    Stopped,
}
