use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::filter::FilterConfig;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BBox {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

impl BBox {
    pub fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self { x1, y1, x2, y2 }
    }

    pub fn width(&self) -> f32 {
        self.x2 - self.x1
    }

    pub fn height(&self) -> f32 {
        self.y2 - self.y1
    }

    pub fn center_x(&self) -> f32 {
        (self.x1 + self.x2) / 2.0
    }

    pub fn center_y(&self) -> f32 {
        (self.y1 + self.y2) / 2.0
    }

    pub fn center(&self) -> (f32, f32) {
        (self.center_x(), self.center_y())
    }

    pub fn area(&self) -> f32 {
        self.width() * self.height()
    }

    pub fn iou(&self, other: &BBox) -> f32 {
        let ix1 = self.x1.max(other.x1);
        let iy1 = self.y1.max(other.y1);
        let ix2 = self.x2.min(other.x2);
        let iy2 = self.y2.min(other.y2);
        let iw = (ix2 - ix1).max(0.0);
        let ih = (iy2 - iy1).max(0.0);
        let intersection = iw * ih;
        let union = self.area() + other.area() - intersection;
        if union <= 0.0 {
            0.0
        } else {
            intersection / union
        }
    }

    pub fn contains(&self, inner: &BBox) -> bool {
        inner.x1 >= self.x1 && inner.y1 >= self.y1 && inner.x2 <= self.x2 && inner.y2 <= self.y2
    }

    pub fn clip(&mut self, w: f32, h: f32) {
        self.x1 = self.x1.clamp(0.0, w);
        self.y1 = self.y1.clamp(0.0, h);
        self.x2 = self.x2.clamp(0.0, w);
        self.y2 = self.y2.clamp(0.0, h);
    }

    pub fn scale(&self, sx: f32, sy: f32) -> BBox {
        BBox {
            x1: self.x1 * sx,
            y1: self.y1 * sy,
            x2: self.x2 * sx,
            y2: self.y2 * sy,
        }
    }

    pub fn from_array(a: [f32; 4]) -> Self {
        Self {
            x1: a[0],
            y1: a[1],
            x2: a[2],
            y2: a[3],
        }
    }

    pub fn as_array(&self) -> [f32; 4] {
        [self.x1, self.y1, self.x2, self.y2]
    }
}

impl Default for BBox {
    fn default() -> Self {
        Self {
            x1: 0.0,
            y1: 0.0,
            x2: 0.0,
            y2: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CocoKeypoint {
    Nose,
    LeftEye,
    RightEye,
    LeftEar,
    RightEar,
    LeftShoulder,
    RightShoulder,
    LeftElbow,
    RightElbow,
    LeftWrist,
    RightWrist,
    LeftHip,
    RightHip,
    LeftKnee,
    RightKnee,
    LeftAnkle,
    RightAnkle,
}

impl CocoKeypoint {
    pub fn name(&self) -> &'static str {
        match self {
            CocoKeypoint::Nose => "nose",
            CocoKeypoint::LeftEye => "left_eye",
            CocoKeypoint::RightEye => "right_eye",
            CocoKeypoint::LeftEar => "left_ear",
            CocoKeypoint::RightEar => "right_ear",
            CocoKeypoint::LeftShoulder => "left_shoulder",
            CocoKeypoint::RightShoulder => "right_shoulder",
            CocoKeypoint::LeftElbow => "left_elbow",
            CocoKeypoint::RightElbow => "right_elbow",
            CocoKeypoint::LeftWrist => "left_wrist",
            CocoKeypoint::RightWrist => "right_wrist",
            CocoKeypoint::LeftHip => "left_hip",
            CocoKeypoint::RightHip => "right_hip",
            CocoKeypoint::LeftKnee => "left_knee",
            CocoKeypoint::RightKnee => "right_knee",
            CocoKeypoint::LeftAnkle => "left_ankle",
            CocoKeypoint::RightAnkle => "right_ankle",
        }
    }

    pub const ALL: [CocoKeypoint; 17] = [
        CocoKeypoint::Nose,
        CocoKeypoint::LeftEye,
        CocoKeypoint::RightEye,
        CocoKeypoint::LeftEar,
        CocoKeypoint::RightEar,
        CocoKeypoint::LeftShoulder,
        CocoKeypoint::RightShoulder,
        CocoKeypoint::LeftElbow,
        CocoKeypoint::RightElbow,
        CocoKeypoint::LeftWrist,
        CocoKeypoint::RightWrist,
        CocoKeypoint::LeftHip,
        CocoKeypoint::RightHip,
        CocoKeypoint::LeftKnee,
        CocoKeypoint::RightKnee,
        CocoKeypoint::LeftAnkle,
        CocoKeypoint::RightAnkle,
    ];

    pub fn skeleton_edges() -> &'static [(CocoKeypoint, CocoKeypoint)] {
        &[
            (CocoKeypoint::Nose, CocoKeypoint::LeftEye),
            (CocoKeypoint::Nose, CocoKeypoint::RightEye),
            (CocoKeypoint::LeftEye, CocoKeypoint::LeftEar),
            (CocoKeypoint::RightEye, CocoKeypoint::RightEar),
            (CocoKeypoint::LeftShoulder, CocoKeypoint::RightShoulder),
            (CocoKeypoint::LeftShoulder, CocoKeypoint::LeftElbow),
            (CocoKeypoint::RightShoulder, CocoKeypoint::RightElbow),
            (CocoKeypoint::LeftElbow, CocoKeypoint::LeftWrist),
            (CocoKeypoint::RightElbow, CocoKeypoint::RightWrist),
            (CocoKeypoint::LeftShoulder, CocoKeypoint::LeftHip),
            (CocoKeypoint::RightShoulder, CocoKeypoint::RightHip),
            (CocoKeypoint::LeftHip, CocoKeypoint::RightHip),
            (CocoKeypoint::LeftHip, CocoKeypoint::LeftKnee),
            (CocoKeypoint::RightHip, CocoKeypoint::RightKnee),
            (CocoKeypoint::LeftKnee, CocoKeypoint::LeftAnkle),
            (CocoKeypoint::RightKnee, CocoKeypoint::RightAnkle),
        ]
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Keypoint {
    pub x: f32,
    pub y: f32,
    pub confidence: f32,
}

impl Default for Keypoint {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            confidence: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PostureClass {
    Unknown,
    Standing,
    Sitting,
    Horizontal,
}

impl PostureClass {
    pub fn label(&self) -> &'static str {
        match self {
            PostureClass::Unknown => "unknown",
            PostureClass::Standing => "standing",
            PostureClass::Sitting => "sitting",
            PostureClass::Horizontal => "horizontal",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostureResult {
    pub posture: PostureClass,
    pub confidence: f32,
    pub torso_angle_deg: Option<f32>,
    pub body_axis_ratio: f32,
}

impl PostureResult {
    pub fn unknown() -> Self {
        Self {
            posture: PostureClass::Unknown,
            confidence: 0.0,
            torso_angle_deg: None,
            body_axis_ratio: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Detection {
    pub bbox: BBox,
    pub confidence: f32,
    pub class_id: usize,
    pub class_name: String,
    pub keypoints: HashMap<CocoKeypoint, Keypoint>,
    pub posture: Option<PostureResult>,
}

#[derive(Debug, Clone)]
pub struct SegDetection {
    pub bbox: BBox,
    pub confidence: f32,
    pub class_id: usize,
    pub class_name: String,
    pub mask_pixels: Vec<u8>,
    pub mask_width: u32,
    pub mask_height: u32,
}

#[derive(Debug, Clone)]
pub struct InferResult {
    pub detections: Vec<Detection>,
    pub seg_detections: Vec<SegDetection>,
    pub model_ms: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineStats {
    pub frames: u64,
    pub detections: u64,
    pub person_detections: u64,
    pub dropped: u64,
    pub filtered_bbox_size: u64,
    pub filtered_mask_size: u64,
    pub filtered_class: u64,
    pub filtered_consensus: u64,
    pub draw_fps: f32,
    pub infer_fps: f32,
    pub source_fps: f32,
    pub source_width: u32,
    pub source_height: u32,
    pub last_age_ms: f32,
    pub last_model_ms: f32,
    pub live_age_ms: f32,
    pub overlay_age_ms: f32,
    pub last_error: Option<String>,
    pub last_status: Option<String>,
}

impl Default for PipelineStats {
    fn default() -> Self {
        Self {
            frames: 0,
            detections: 0,
            person_detections: 0,
            dropped: 0,
            filtered_bbox_size: 0,
            filtered_mask_size: 0,
            filtered_class: 0,
            filtered_consensus: 0,
            draw_fps: 0.0,
            infer_fps: 0.0,
            source_fps: 0.0,
            source_width: 0,
            source_height: 0,
            last_age_ms: 0.0,
            last_model_ms: 0.0,
            live_age_ms: 0.0,
            overlay_age_ms: 0.0,
            last_error: None,
            last_status: Some("idle".into()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CropMode {
    Off,
    Center,
    Follow,
}

impl std::fmt::Display for CropMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CropMode::Off => write!(f, "off"),
            CropMode::Center => write!(f, "center"),
            CropMode::Follow => write!(f, "follow"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverlayStyle {
    Classic,
    ThermalKeypoints,
}

impl std::fmt::Display for OverlayStyle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OverlayStyle::Classic => write!(f, "classic"),
            OverlayStyle::ThermalKeypoints => write!(f, "thermal-keypoints"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisplayMode {
    Live,
    Inference,
}

impl std::fmt::Display for DisplayMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DisplayMode::Live => write!(f, "live"),
            DisplayMode::Inference => write!(f, "inference"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SegAnnotationStyle {
    #[serde(rename = "contours")]
    Contours,
    #[default]
    #[serde(rename = "contours-fill")]
    ContoursFill,
    #[serde(rename = "fill")]
    Fill,
    #[serde(rename = "bbox-only")]
    BboxOnly,
}

impl SegAnnotationStyle {
    pub fn label(&self) -> &'static str {
        match self {
            SegAnnotationStyle::Contours => "Contours",
            SegAnnotationStyle::ContoursFill => "Contours + Fill",
            SegAnnotationStyle::Fill => "Fill Only",
            SegAnnotationStyle::BboxOnly => "Bbox Only",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PoseAnnotationStyle {
    #[default]
    #[serde(rename = "bbox-keypoints")]
    BboxAndKeypoints,
    #[serde(rename = "keypoints")]
    KeypointsOnly,
    #[serde(rename = "keypoint-polygon")]
    KeypointPolygon,
}

impl PoseAnnotationStyle {
    pub fn label(&self) -> &'static str {
        match self {
            PoseAnnotationStyle::BboxAndKeypoints => "Bbox + Keypoints",
            PoseAnnotationStyle::KeypointsOnly => "Keypoints Only",
            PoseAnnotationStyle::KeypointPolygon => "Keypoint Polygon",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineConfig {
    pub model_id: String,
    pub model_path: Option<String>,
    pub source_label: String,
    pub confidence: f32,
    pub keypoint_confidence: f32,
    pub pose_nms_iou: f32,
    pub seg_nms_iou: f32,
    pub target_fps: f32,
    pub max_fps: f32,
    pub pose_max_fps: f32,
    pub seg_max_fps: f32,
    pub overlay_style: OverlayStyle,
    pub display_mode: DisplayMode,
    pub crop_mode: CropMode,
    pub crop_size: u32,
    pub crop_margin: f32,
    pub show_keypoint_labels: bool,
    pub show_segmentation: bool,
    pub label_scale: f32,
    pub preview_width: u32,
    pub preview_height: u32,
    pub source_width: u32,
    pub source_height: u32,
    pub preview_fps: f32,
    pub seg_model_path: Option<String>,
    pub seg_confidence: f32,
    pub seg_annotation_style: SegAnnotationStyle,
    pub pose_annotation_style: PoseAnnotationStyle,
    pub seg_class_filter: Vec<String>,
    pub profile_name: Option<String>,
    #[serde(default)]
    pub filter_config: FilterConfig,
    pub headless: bool,
    pub verbose: bool,
}

impl Default for PipelineConfig {
    fn default() -> Self {
        Self {
            model_id: "yolov8n-pose-640".into(),
            model_path: Some(
                "models/yolov8/keypoint-detection/7ee34fce76456d9ff4cfe6e7049aad1e/weights.onnx"
                    .into(),
            ),
            source_label: "simulated".into(),
            confidence: 0.35,
            keypoint_confidence: 0.05,
            pose_nms_iou: 0.45,
            seg_nms_iou: 0.45,
            target_fps: 8.0,
            max_fps: 4.0,
            pose_max_fps: 4.0,
            seg_max_fps: 4.0,
            overlay_style: OverlayStyle::Classic,
            display_mode: DisplayMode::Inference,
            crop_mode: CropMode::Off,
            crop_size: 640,
            crop_margin: 1.6,
            show_keypoint_labels: false,
            show_segmentation: false,
            label_scale: 1.0,
            preview_width: 640,
            preview_height: 360,
            source_width: 640,
            source_height: 480,
            preview_fps: 12.0,
            seg_model_path: None,
            seg_confidence: 0.35,
            seg_annotation_style: SegAnnotationStyle::ContoursFill,
            pose_annotation_style: PoseAnnotationStyle::BboxAndKeypoints,
            seg_class_filter: vec!["person".to_string()],
            profile_name: None,
            filter_config: FilterConfig::default(),
            headless: false,
            verbose: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LogMessage {
    pub timestamp: chrono::DateTime<chrono::Local>,
    pub level: LogLevel,
    pub prefix: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
        }
    }
}

#[derive(Debug, Clone)]
pub struct FrameData {
    pub frame_id: u64,
    pub width: u32,
    pub height: u32,
    pub rgba_pixels: Vec<u8>,
    pub detections: Vec<Detection>,
}

#[derive(Debug, Clone)]
pub enum ServiceCommand {
    Start(PipelineConfig),
    Pause,
    Resume,
    Stop,
    UpdateConfig(PipelineConfig),
    UpdateProfileToml(String),
    UpdateFilters(FilterConfig),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServicePhase {
    Idle,
    Starting,
    Running,
    Paused,
    Stopping,
    Error,
}

impl ServicePhase {
    pub fn label(&self) -> &'static str {
        match self {
            ServicePhase::Idle => "Idle",
            ServicePhase::Starting => "Starting",
            ServicePhase::Running => "Running",
            ServicePhase::Paused => "Paused",
            ServicePhase::Stopping => "Stopping",
            ServicePhase::Error => "Error",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModelState {
    Unloaded,
    Loading,
    Ready,
    Inferring,
    Error,
}

impl ModelState {
    pub fn label(&self) -> &'static str {
        match self {
            ModelState::Unloaded => "Unloaded",
            ModelState::Loading => "Loading",
            ModelState::Ready => "Ready",
            ModelState::Inferring => "Inferring",
            ModelState::Error => "Error",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ModelSnapshot {
    pub name: String,
    pub task_type: crate::workspace::TaskType,
    pub state: ModelState,
    pub fps: f32,
    pub inference_ms: f32,
    pub detections: u32,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ServiceStatus {
    pub phase: ServicePhase,
    pub source_label: String,
    pub source_resolution: (u32, u32),
    pub models: Vec<ModelSnapshot>,
    pub message: Option<String>,
}

impl Default for ServiceStatus {
    fn default() -> Self {
        Self {
            phase: ServicePhase::Idle,
            source_label: String::new(),
            source_resolution: (0, 0),
            models: Vec::new(),
            message: None,
        }
    }
}

#[cfg(test)]
mod bbox_tests {
    use super::BBox;

    #[test]
    fn bbox_new_and_accessors() {
        let b = BBox::new(10.0, 20.0, 110.0, 70.0);
        assert_eq!(b.x1, 10.0);
        assert_eq!(b.y1, 20.0);
        assert_eq!(b.x2, 110.0);
        assert_eq!(b.y2, 70.0);
    }

    #[test]
    fn bbox_width_height() {
        let b = BBox::new(10.0, 5.0, 210.0, 25.0);
        assert_eq!(b.width(), 200.0);
        assert_eq!(b.height(), 20.0);
    }

    #[test]
    fn bbox_center() {
        let b = BBox::new(0.0, 0.0, 100.0, 60.0);
        assert_eq!(b.center_x(), 50.0);
        assert_eq!(b.center_y(), 30.0);
        assert_eq!(b.center(), (50.0, 30.0));
    }

    #[test]
    fn bbox_area() {
        let b = BBox::new(0.0, 0.0, 30.0, 40.0);
        assert_eq!(b.area(), 1200.0);
    }

    #[test]
    fn bbox_iou_identical() {
        let a = BBox::new(0.0, 0.0, 100.0, 100.0);
        assert!((a.iou(&a) - 1.0).abs() < 0.001);
    }

    #[test]
    fn bbox_iou_half_overlap() {
        let a = BBox::new(0.0, 0.0, 100.0, 100.0);
        let b = BBox::new(50.0, 0.0, 150.0, 100.0);
        // intersection = 50x100 = 5000, union = 10000+10000-5000 = 15000, iou = 0.333
        assert!((a.iou(&b) - 1.0 / 3.0).abs() < 0.01);
    }

    #[test]
    fn bbox_iou_no_overlap() {
        let a = BBox::new(0.0, 0.0, 100.0, 100.0);
        let b = BBox::new(200.0, 200.0, 300.0, 300.0);
        assert_eq!(a.iou(&b), 0.0);
    }

    #[test]
    fn bbox_iou_zero_sized() {
        let a = BBox::new(0.0, 0.0, 0.0, 0.0);
        let b = BBox::new(0.0, 0.0, 0.0, 0.0);
        assert_eq!(a.iou(&b), 0.0);
    }

    #[test]
    fn bbox_contains_true() {
        let outer = BBox::new(0.0, 0.0, 100.0, 100.0);
        let inner = BBox::new(20.0, 20.0, 80.0, 80.0);
        assert!(outer.contains(&inner));
    }

    #[test]
    fn bbox_contains_partial_false() {
        let outer = BBox::new(0.0, 0.0, 100.0, 100.0);
        let inner = BBox::new(50.0, 50.0, 150.0, 150.0);
        assert!(!outer.contains(&inner));
    }

    #[test]
    fn bbox_clip() {
        let mut b = BBox::new(-10.0, -20.0, 120.0, 80.0);
        b.clip(100.0, 60.0);
        assert_eq!(b.x1, 0.0);
        assert_eq!(b.y1, 0.0);
        assert_eq!(b.x2, 100.0);
        assert_eq!(b.y2, 60.0);
    }

    #[test]
    fn bbox_scale() {
        let b = BBox::new(10.0, 20.0, 30.0, 40.0);
        let s = b.scale(2.0, 3.0);
        assert_eq!(s.x1, 20.0);
        assert_eq!(s.y1, 60.0);
        assert_eq!(s.x2, 60.0);
        assert_eq!(s.y2, 120.0);
    }

    #[test]
    fn bbox_from_array_and_back() {
        let a = [10.0, 20.0, 110.0, 70.0];
        let b = BBox::from_array(a);
        assert_eq!(b.as_array(), a);
    }

    #[test]
    fn bbox_default() {
        let b = BBox::default();
        assert_eq!(b.as_array(), [0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn bbox_serialization_roundtrip() {
        let b = BBox::new(10.0, 20.0, 110.0, 70.0);
        let json = serde_json::to_string(&b).unwrap();
        let parsed: BBox = serde_json::from_str(&json).unwrap();
        assert_eq!(b.as_array(), parsed.as_array());
    }
}
