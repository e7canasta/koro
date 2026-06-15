use serde::Deserialize;

use crate::{BodyPartsInferenceConfig, SceneInferenceConfig};
use robo_contracts::{GeometryRule, ImagePoint, RuleId, RuleStyle, ZonePolygon};

// ── Pipeline engine config ([engine] in project.toml) ──

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct EngineConfig {
    #[serde(default)]
    pub inference: Option<InferenceConfig>,
    #[serde(default)]
    pub mana_bus: Option<ManaBusConfig>,
    #[serde(default)]
    pub geometry: Option<GeometryStageConfig>,
    #[serde(default)]
    pub annotation: Option<AnnotationStageConfig>,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            inference: None,
            mana_bus: None,
            geometry: None,
            annotation: None,
        }
    }
}

// ── mana-bus inference source ──

#[derive(Debug, Clone, Deserialize)]
pub struct ManaBusConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_mana_bus_node_id")]
    pub node_id: String,
    #[serde(default = "default_true")]
    pub subscribe_detections: bool,
    #[serde(default = "default_true")]
    pub subscribe_poses: bool,
    #[serde(default = "default_true")]
    pub subscribe_segments: bool,
    #[serde(default = "default_mana_bus_poll_ms")]
    pub poll_ms: u64,
    #[serde(default = "default_mana_bus_stale_after_ms")]
    pub stale_after_ms: u64,
    #[serde(default = "default_mana_bus_hold_last_ms")]
    pub hold_last_ms: u64,
}

impl Default for ManaBusConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            node_id: default_mana_bus_node_id(),
            subscribe_detections: true,
            subscribe_poses: true,
            subscribe_segments: true,
            poll_ms: default_mana_bus_poll_ms(),
            stale_after_ms: default_mana_bus_stale_after_ms(),
            hold_last_ms: default_mana_bus_hold_last_ms(),
        }
    }
}

fn default_mana_bus_node_id() -> String {
    "cam_north".into()
}

fn default_mana_bus_poll_ms() -> u64 {
    16
}

fn default_mana_bus_stale_after_ms() -> u64 {
    500
}

fn default_mana_bus_hold_last_ms() -> u64 {
    2000
}

// ── Inference ──

#[derive(Debug, Clone, Deserialize)]
pub struct InferenceConfig {
    /// Direct path to ONNX model file (takes precedence over family/size).
    #[serde(default)]
    pub model_path: Option<String>,
    /// YOLO family: "yolo8", "yolo11", "yolo26".
    #[serde(default)]
    pub model_family: Option<String>,
    /// YOLO size: "n", "s", "m", "l", "x".
    #[serde(default)]
    pub model_size: Option<String>,
    /// YOLO task: "detect", "pose", "segment", "obb", "classify".
    #[serde(default)]
    pub model_task: Option<String>,
    /// Run inference every N frames (1 = every frame, 2 = every other, etc).
    #[serde(default = "default_infer_every")]
    pub infer_every_n_frames: u32,
    /// Crop YOLO input to detected person region for faster inference.
    #[serde(default)]
    pub yolo_crop_tracking: bool,
    /// Run full-frame YOLO every N frames when crop tracking is enabled.
    #[serde(default = "default_crop_full_every")]
    pub yolo_crop_full_every: u32,
    /// Extra padding around person bbox for YOLO crop (as fraction of bbox size).
    #[serde(default = "default_crop_padding")]
    pub yolo_crop_padding_pct: f32,
    #[serde(default = "default_infer_confidence")]
    pub confidence: f32,
    #[serde(default = "default_infer_confidence")]
    pub keypoint_confidence: f32,
    #[serde(default = "default_nms_iou")]
    pub nms_iou: f32,
    #[serde(default)]
    pub use_int8: bool,
    #[serde(default)]
    pub body_parts: Option<BodyPartsInferenceConfig>,
    #[serde(default)]
    pub scene: Option<SceneInferenceConfig>,
    #[serde(default)]
    pub yolo_seg: Option<YoloSegConfig>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct YoloSegConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub model_family: Option<String>,
    #[serde(default)]
    pub model_size: Option<String>,
    #[serde(default = "default_infer_every")]
    pub infer_every_n_frames: u32,
    #[serde(default = "default_infer_confidence")]
    pub confidence: f32,
    #[serde(default = "default_nms_iou")]
    pub nms_iou: f32,
    #[serde(default = "default_seg_classes")]
    pub classes: Vec<String>,
}

fn default_seg_classes() -> Vec<String> {
    vec!["person".into(), "bed".into(), "chair".into()]
}

impl YoloSegConfig {
    pub fn effective_model_name(&self) -> Option<String> {
        let family = self.model_family.as_deref()?;
        let size = self.model_size.as_deref().unwrap_or("n");
        Some(format!("models/{family}{size}-seg-int8.onnx"))
    }
}

impl InferenceConfig {
    /// Build the effective ONNX model name from family/size/task.
    /// Returns `None` if neither model_path nor family is set.
    pub fn effective_model_name(&self) -> Option<String> {
        if let Some(ref path) = self.model_path {
            return Some(path.clone());
        }
        let family = self.model_family.as_deref()?;
        let size = self.model_size.as_deref().unwrap_or("n");
        let task = self.model_task.as_deref().unwrap_or("pose");
        let suffix = match task {
            "detect" | "det" => "",
            "pose" => "-pose",
            "segment" | "seg" => "-seg",
            "obb" => "-obb",
            "classify" | "cls" => "-cls",
            _ => "-pose",
        };
        let int8_suffix = if self.use_int8 { "-int8" } else { "" };
        Some(format!("models/{family}{size}{suffix}{int8_suffix}.onnx"))
    }
}

fn default_infer_confidence() -> f32 {
    0.45
}
fn default_nms_iou() -> f32 {
    0.7
}
fn default_infer_every() -> u32 {
    1
}
fn default_crop_full_every() -> u32 {
    30
}
fn default_crop_padding() -> f32 {
    0.25
}

impl Default for InferenceConfig {
    fn default() -> Self {
        Self {
            model_path: None,
            model_family: None,
            model_size: None,
            model_task: None,
            infer_every_n_frames: default_infer_every(),
            yolo_crop_tracking: false,
            yolo_crop_full_every: default_crop_full_every(),
            yolo_crop_padding_pct: default_crop_padding(),
            confidence: default_infer_confidence(),
            keypoint_confidence: default_infer_confidence(),
            nms_iou: default_nms_iou(),
            use_int8: false,
            body_parts: None,
            scene: None,
            yolo_seg: None,
        }
    }
}

// ── Geometry ──

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct GeometryStageConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub zones: Vec<ZoneDef>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ZoneDef {
    pub id: String,
    #[serde(default)]
    pub label: String,
    pub vertices: Vec<[f32; 2]>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

impl ZoneDef {
    pub fn to_geometry_rule(&self) -> GeometryRule {
        GeometryRule::Zone(ZonePolygon {
            id: RuleId::new(),
            label: if self.label.is_empty() {
                self.id.clone()
            } else {
                self.label.clone()
            },
            vertices: self
                .vertices
                .iter()
                .map(|v| ImagePoint { x: v[0], y: v[1] })
                .collect(),
            enabled: self.enabled,
            style: RuleStyle::default(),
        })
    }
}

// ── Annotation ──

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct AnnotationStageConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub annotators: Vec<String>,
}

impl Default for AnnotationStageConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            annotators: vec!["box".into(), "pose".into()],
        }
    }
}
