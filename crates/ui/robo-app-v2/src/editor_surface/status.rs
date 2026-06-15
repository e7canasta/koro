use crate::stream_session::{DetectionInfo, StreamRunState};

#[derive(Clone)]
#[allow(dead_code)]
pub struct ActiveEditorStatus {
    pub kind: EditorDocumentKind,
    pub label: String,
    pub state: StreamRunState,
    pub target_fps: f32,
    pub observed_fps: f32,
    pub frame_size: Option<(u32, u32)>,
    pub frame_count: u64,
    pub source_frame_count: u64,
    pub delivery_latency_ms: Option<f32>,
    pub is_immersive: bool,
    pub overlay_visible: bool,
    pub show_grid: bool,
    pub grid_label: String,
    pub cursor_px: Option<String>,
    pub cursor_cell: Option<String>,
    pub message: String,
    pub inference_active: bool,
    pub inference_can_start: bool,
    pub inference_model_name: Option<String>,
    pub scene_active: bool,
    pub scene_available: bool,
    pub scene_model_name: Option<String>,
    pub scene_mask_active: bool,
    pub scene_class_count: usize,
    pub body_parts_active: bool,
    pub body_parts_available: bool,
    pub body_parts_model_name: Option<String>,
    pub body_parts_mask_active: bool,
    pub body_parts_cell_count: usize,
    pub body_parts_polygon_count: usize,
    pub body_parts_cell_size_px: Option<u32>,
    pub detection_count: usize,
    pub person_count: usize,
    pub person_count_bounce: f32,
    pub detections: Vec<DetectionInfo>,
    pub statusbar_config: robo_config::StatusBarConfig,
    pub dropped_frame_count: u64,
    pub render_image_build_ms: Option<f32>,
    pub canvas_revision: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum EditorDocumentKind {
    Stream,
    Image,
    Recording,
    Config,
    Canvas2D,
    Canvas3D,
}

impl EditorDocumentKind {
    pub fn label(self) -> &'static str {
        match self {
            EditorDocumentKind::Stream => "Stream",
            EditorDocumentKind::Image => "Image",
            EditorDocumentKind::Recording => "Recording",
            EditorDocumentKind::Config => "Config",
            EditorDocumentKind::Canvas2D => "Canvas 2D",
            EditorDocumentKind::Canvas3D => "Canvas 3D",
        }
    }
}
