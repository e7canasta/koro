use serde::{Deserialize, Serialize};

use crate::{DetectionId, FrameId, ImagePoint, ImageRect, ModelId, StreamId};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Detection2D {
    pub id: DetectionId,
    pub class_label: String,
    pub confidence: f32,
    pub bbox: ImageRect,
    pub keypoints: Vec<Keypoint2D>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Keypoint2D {
    pub label: String,
    pub point: ImagePoint,
    pub confidence: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetectionSet {
    pub stream_id: StreamId,
    pub frame_id: FrameId,
    pub model_id: ModelId,
    pub detections: Vec<Detection2D>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelHealth {
    pub model_id: ModelId,
    pub label: String,
    pub ready: bool,
    pub observed_fps: f32,
    pub inference_ms: f32,
    pub message: Option<String>,
}
