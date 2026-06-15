mod convert;

use std::collections::HashMap;

use image::{DynamicImage, RgbaImage};
use robo_contracts::{Detection2D, DetectionSet, InferenceCommand, ModelHealth, ModelId, StreamId};
use ultralytics_inference::{InferenceConfig as UltraConfig, YOLOModel};
use ultralytics_inference::logging::set_verbose;

pub use convert::{robo_detections_to_contract_detections, yolo_results_to_robo_detections};

pub struct YoloInferenceConfig {
    /// Direct path to ONNX model file.
    pub model_path: Option<String>,
    /// YOLO family: "yolo8", "yolo11", "yolo26".
    pub model_family: Option<String>,
    /// Model size: "n", "s", "m", "l", "x".
    pub model_size: String,
    /// Task: "detect", "pose", "segment", "obb", "classify".
    pub model_task: String,
    pub confidence: f32,
    pub iou: f32,
    pub use_int8: bool,
}

impl YoloInferenceConfig {
    pub fn effective_model_name(&self) -> Option<String> {
        if let Some(ref path) = self.model_path {
            return Some(path.clone());
        }
        let family = self.model_family.as_deref()?;
        let suffix = match self.model_task.as_str() {
            "detect" | "det" => "",
            "pose" => "-pose",
            "segment" | "seg" => "-seg",
            "obb" => "-obb",
            "classify" | "cls" => "-cls",
            _ => "-pose",
        };
        let int8_suffix = if self.use_int8 { "-int8" } else { "" };
        Some(format!(
            "models/{}{}{}{}.onnx",
            family,
            self.model_size,
            suffix,
            int8_suffix
        ))
    }
}

#[derive(Debug, Default)]
pub struct InferenceEngine {
    yolo: Option<LoadedYolo>,
    model_health: HashMap<ModelId, ModelHealth>,
    latest_by_stream: HashMap<StreamId, DetectionSet>,
}

#[derive(Debug)]
struct LoadedYolo {
    model: YOLOModel,
    model_id: ModelId,
    label: String,
    model_path: String,
    expect_pose: bool,
    first_frame_warned: bool,
    #[allow(dead_code)]
    confidence: f32,
    #[allow(dead_code)]
    iou: f32,
}

impl InferenceEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load_yolo(&mut self, config: YoloInferenceConfig) -> anyhow::Result<()> {
        set_verbose(false);
        let model_name = config
            .effective_model_name()
            .ok_or_else(|| anyhow::anyhow!("No model_path or model_family configured for YOLO inference"))?;

        let expect_pose = model_name.contains("pose") || model_name.contains("keypoint") || config.model_task == "pose";

        let ultra_config = UltraConfig::new()
            .with_confidence(config.confidence)
            .with_iou(config.iou);

        let model = YOLOModel::load_with_config(&model_name, ultra_config)?;
        let model_id = ModelId::new();
        let ep_label = model.execution_provider().to_string();

        self.yolo = Some(LoadedYolo {
            model,
            model_id,
            label: ep_label,
            model_path: model_name,
            expect_pose,
            first_frame_warned: false,
            confidence: config.confidence,
            iou: config.iou,
        });

        Ok(())
    }

    pub fn yolo_model_id(&self) -> Option<ModelId> {
        self.yolo.as_ref().map(|y| y.model_id)
    }

    pub fn yolo_label(&self) -> Option<&str> {
        self.yolo.as_ref().map(|y| y.label.as_str())
    }

    pub fn infer_bgra(
        &mut self,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> anyhow::Result<Vec<Detection2D>> {
        let Some(ref mut loaded) = self.yolo else {
            return Ok(Vec::new());
        };

        let image = bgra_to_dynamic_image(pixels, width, height);
        let results = loaded.model.predict_image(&image, String::new())?;

        let detections: Vec<Detection2D> = results
            .iter()
            .flat_map(|r| {
                let robo_dets = yolo_results_to_robo_detections(r, width, height);
                robo_detections_to_contract_detections(&robo_dets, width, height)
            })
            .collect();

        // first-frame diagnostics: warn if pose model produces no keypoints
        if !loaded.first_frame_warned {
            loaded.first_frame_warned = true;
            let has_any_keypoints = detections.iter().any(|d| !d.keypoints.is_empty());
            if loaded.expect_pose && !has_any_keypoints {
                tracing::debug!(
                    "pose model '{}' produced {} detections but 0 with keypoints",
                    loaded.model_path,
                    detections.len(),
                );
            }
        }

        Ok(detections)
    }

    pub fn apply(&mut self, command: InferenceCommand) -> Option<DetectionSet> {
        match command {
            InferenceCommand::PublishDetections(detections) => {
                self.latest_by_stream
                    .insert(detections.stream_id, detections.clone());
                Some(detections)
            }
        }
    }

    pub fn set_model_health(&mut self, health: ModelHealth) {
        self.model_health.insert(health.model_id, health);
    }

    pub fn model_health(&self, model_id: ModelId) -> Option<&ModelHealth> {
        self.model_health.get(&model_id)
    }

    pub fn latest_detections(&self, stream_id: StreamId) -> Option<&DetectionSet> {
        self.latest_by_stream.get(&stream_id)
    }
}

fn bgra_to_dynamic_image(pixels: &[u8], width: u32, height: u32) -> DynamicImage {
    let w = width as usize;
    let h = height as usize;
    let expected = w * h * 4;
    if pixels.len() < expected {
        return DynamicImage::new_rgba8(w as u32, h as u32);
    }

    let mut rgba = RgbaImage::new(width, height);
    for y in 0..h {
        for x in 0..w {
            let src_idx = (y * w + x) * 4;
            rgba.put_pixel(
                x as u32,
                y as u32,
                image::Rgba([
                    pixels[src_idx + 2],
                    pixels[src_idx + 1],
                    pixels[src_idx],
                    pixels[src_idx + 3],
                ]),
            );
        }
    }

    DynamicImage::ImageRgba8(rgba)
}

#[cfg(test)]
mod tests {
    use super::*;
    use robo_contracts::FrameId;

    #[test]
    fn engine_default_is_empty() {
        let engine = InferenceEngine::new();
        assert!(engine.yolo.is_none());
        assert!(engine.yolo_model_id().is_none());
    }

    #[test]
    fn apply_publish_detections_stores_and_returns() {
        let mut engine = InferenceEngine::new();
        let det = Detection2D {
            id: robo_contracts::DetectionId::new(),
            class_label: "person".into(),
            confidence: 0.95,
            bbox: robo_contracts::ImageRect {
                min: robo_contracts::ImagePoint { x: 0.1, y: 0.1 },
                max: robo_contracts::ImagePoint { x: 0.5, y: 0.5 },
            },
            keypoints: Vec::new(),
        };

        let stream_id = StreamId::new();
        let model_id = ModelId::new();
        let ds = DetectionSet {
            stream_id,
            frame_id: FrameId::ZERO,
            model_id,
            detections: vec![det.clone()],
        };

        let result = engine.apply(InferenceCommand::PublishDetections(ds.clone()));
        assert!(result.is_some());
        let stored = engine.latest_detections(stream_id);
        assert_eq!(stored.unwrap().detections.len(), 1);
    }

    #[test]
    fn model_health_tracks_models() {
        let mut engine = InferenceEngine::new();
        let model_id = ModelId::new();
        let health = ModelHealth {
            model_id,
            label: "test".into(),
            ready: true,
            observed_fps: 30.0,
            inference_ms: 15.0,
            message: None,
        };
        engine.set_model_health(health.clone());

        let got = engine.model_health(model_id);
        assert!(got.is_some());
        assert!(got.unwrap().ready);
    }

    #[test]
    fn bgra_to_dynamic_image_converts() {
        let pixels = vec![
            255u8, 0, 0, 255,
            0, 255, 0, 255,
            0, 0, 255, 255,
            128, 128, 128, 128,
        ];
        let img = bgra_to_dynamic_image(&pixels, 2, 2);
        assert_eq!(img.width(), 2);
        assert_eq!(img.height(), 2);

        let rgba = img.to_rgba8();
        assert_eq!(rgba.get_pixel(0, 0).0, [0, 0, 255, 255]);
        assert_eq!(rgba.get_pixel(1, 0).0, [0, 255, 0, 255]);
        assert_eq!(rgba.get_pixel(0, 1).0, [255, 0, 0, 255]);
        assert_eq!(rgba.get_pixel(1, 1).0, [128, 128, 128, 128]);
    }
}
