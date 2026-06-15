use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskType {
    #[serde(rename = "keypoint-detection")]
    KeypointDetection,
    #[serde(rename = "instance-segmentation")]
    InstanceSegmentation,
    #[serde(other)]
    Unknown,
}

impl TaskType {
    pub fn label(&self) -> &'static str {
        match self {
            TaskType::KeypointDetection => "Pose",
            TaskType::InstanceSegmentation => "Seg",
            TaskType::Unknown => "???",
        }
    }

    pub fn detect_from_config(json: &str) -> Self {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(json) {
            if let Some(task) = v.get("task_type").and_then(|t| t.as_str()) {
                return match task {
                    "keypoint-detection" => TaskType::KeypointDetection,
                    "instance-segmentation" => TaskType::InstanceSegmentation,
                    _ => TaskType::Unknown,
                };
            }
        }
        TaskType::Unknown
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamProfile {
    pub name: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelEntry {
    pub path: PathBuf,
    pub task_type: TaskType,
    pub enabled: bool,
    pub confidence: f32,
    pub max_fps: f32,
    #[serde(default = "default_nms_iou")]
    pub nms_iou_threshold: f32,
    #[serde(default)]
    pub pose_annotation_style: crate::PoseAnnotationStyle,
    #[serde(default)]
    pub seg_annotation_style: crate::SegAnnotationStyle,
    #[serde(default)]
    pub class_filter: Vec<String>,
    #[serde(skip)]
    pub class_names: Vec<String>,
}

fn default_nms_iou() -> f32 {
    0.45
}

impl ModelEntry {
    pub fn name(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| self.path.to_string_lossy().to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub streams: Vec<StreamProfile>,
    pub active_stream: Option<String>,
    pub models: Vec<ModelEntry>,
    pub target_fps: f32,
    pub max_fps: f32,
    pub overlay_style: crate::OverlayStyle,
    pub display_mode: crate::DisplayMode,
    pub preview_fps: f32,
    pub show_keypoint_labels: bool,
    pub profile_name: Option<String>,
    #[serde(default)]
    pub filter_config: crate::FilterConfig,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            streams: Vec::new(),
            active_stream: None,
            models: Vec::new(),
            target_fps: 8.0,
            max_fps: 4.0,
            overlay_style: crate::OverlayStyle::Classic,
            display_mode: crate::DisplayMode::Inference,
            preview_fps: 12.0,
            show_keypoint_labels: false,
            profile_name: None,
            filter_config: crate::FilterConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppPhase {
    Setup,
    Connecting,
    Ready,
    Running,
    Paused,
    Error,
}

impl AppPhase {
    pub fn label(&self) -> &'static str {
        match self {
            AppPhase::Setup => "Setup",
            AppPhase::Connecting => "Connecting",
            AppPhase::Ready => "Ready",
            AppPhase::Running => "Running",
            AppPhase::Paused => "Paused",
            AppPhase::Error => "Error",
        }
    }
}
