use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct BodyPartsInferenceConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_body_parts_model_path")]
    pub model_path: String,
    #[serde(default)]
    pub classes_path: Option<String>,
    #[serde(default)]
    pub colors_path: Option<String>,
    #[serde(default)]
    pub overlay_mode: BodyPartsOverlayMode,
    #[serde(default = "default_crop_aspect_ratio")]
    pub crop_aspect_ratio: String,
    #[serde(default = "default_crop_target_person_height")]
    pub crop_target_person_height: f32,
    #[serde(default = "default_crop_padding_pct")]
    pub crop_padding_pct: f32,
    #[serde(default = "default_min_coverage")]
    pub min_coverage: f32,
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    #[serde(default = "default_mask_min_confidence")]
    pub mask_min_confidence: f32,
    #[serde(default = "default_true")]
    pub mask_clip_to_person_bbox: bool,
    #[serde(default = "default_true")]
    pub show_crop_region: bool,
    #[serde(default = "default_polygon_min_area_px")]
    pub polygon_min_area_px: f32,
    #[serde(default = "default_polygon_simplify_px")]
    pub polygon_simplify_px: f32,
    #[serde(default = "default_polygon_max_points")]
    pub polygon_max_points: usize,
    /// Run body-parts inference every N source frames (1 = every frame).
    #[serde(default = "default_body_parts_infer_every")]
    pub infer_every_n_frames: u32,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BodyPartsOverlayMode {
    Grid,
    Polygons,
    Both,
    Mask,
}

impl BodyPartsOverlayMode {
    pub fn shows_grid(self) -> bool {
        matches!(self, Self::Grid | Self::Both)
    }

    pub fn shows_polygons(self) -> bool {
        matches!(self, Self::Polygons | Self::Both)
    }

    pub fn shows_mask(self) -> bool {
        matches!(self, Self::Mask)
    }
}

impl Default for BodyPartsOverlayMode {
    fn default() -> Self {
        Self::Grid
    }
}

impl Default for BodyPartsInferenceConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            model_path: default_body_parts_model_path(),
            classes_path: None,
            colors_path: None,
            overlay_mode: BodyPartsOverlayMode::default(),
            crop_aspect_ratio: default_crop_aspect_ratio(),
            crop_target_person_height: default_crop_target_person_height(),
            crop_padding_pct: default_crop_padding_pct(),
            min_coverage: default_min_coverage(),
            opacity: default_opacity(),
            mask_min_confidence: default_mask_min_confidence(),
            mask_clip_to_person_bbox: default_true(),
            show_crop_region: default_true(),
            polygon_min_area_px: default_polygon_min_area_px(),
            polygon_simplify_px: default_polygon_simplify_px(),
            polygon_max_points: default_polygon_max_points(),
            infer_every_n_frames: default_body_parts_infer_every(),
        }
    }
}

fn default_body_parts_model_path() -> String {
    "models/FCN-ResNet18-MHP-640x360/fcn_resnet18.onnx".into()
}

fn default_crop_aspect_ratio() -> String {
    "model".into()
}

fn default_crop_target_person_height() -> f32 {
    0.75
}

fn default_crop_padding_pct() -> f32 {
    0.15
}

fn default_min_coverage() -> f32 {
    0.25
}

fn default_opacity() -> f32 {
    0.45
}

fn default_mask_min_confidence() -> f32 {
    0.55
}

fn default_true() -> bool {
    true
}

fn default_polygon_min_area_px() -> f32 {
    128.0
}

fn default_polygon_simplify_px() -> f32 {
    6.0
}

fn default_polygon_max_points() -> usize {
    24
}
fn default_body_parts_infer_every() -> u32 {
    6
}

#[cfg(test)]
mod tests {
    use crate::{BodyPartsOverlayMode, ProjectConfig};

    #[test]
    fn parses_body_parts_config_with_defaults() {
        let toml = r#"
            [engine.inference]
            model_path = "models/yolov8.onnx"

            [engine.inference.body_parts]
            enabled = true
        "#;

        let project: ProjectConfig = toml::from_str(toml).unwrap();
        let body_parts = project.engine.inference.unwrap().body_parts.unwrap();

        assert!(body_parts.enabled);
        assert_eq!(
            body_parts.model_path,
            "models/FCN-ResNet18-MHP-640x360/fcn_resnet18.onnx"
        );
        assert_eq!(body_parts.overlay_mode, BodyPartsOverlayMode::Grid);
        assert_eq!(body_parts.crop_aspect_ratio, "model");
        assert!((body_parts.crop_target_person_height - 0.75).abs() < 0.001);
        assert!((body_parts.crop_padding_pct - 0.15).abs() < 0.001);
        assert!((body_parts.min_coverage - 0.25).abs() < 0.001);
        assert!((body_parts.opacity - 0.45).abs() < 0.001);
        assert!((body_parts.mask_min_confidence - 0.55).abs() < 0.001);
        assert!(body_parts.mask_clip_to_person_bbox);
        assert!(body_parts.show_crop_region);
        assert!((body_parts.polygon_min_area_px - 128.0).abs() < 0.001);
        assert!((body_parts.polygon_simplify_px - 6.0).abs() < 0.001);
        assert_eq!(body_parts.polygon_max_points, 24);
    }

    #[test]
    fn parses_body_parts_overlay_mode_both() {
        let toml = r#"
            [engine.inference.body_parts]
            enabled = true
            overlay_mode = "both"
        "#;

        let project: ProjectConfig = toml::from_str(toml).unwrap();
        let body_parts = project.engine.inference.unwrap().body_parts.unwrap();

        assert_eq!(body_parts.overlay_mode, BodyPartsOverlayMode::Both);
        assert!(body_parts.overlay_mode.shows_grid());
        assert!(body_parts.overlay_mode.shows_polygons());
    }

    #[test]
    fn parses_body_parts_overlay_mode_mask() {
        let toml = r#"
            [engine.inference.body_parts]
            enabled = true
            overlay_mode = "mask"
        "#;

        let project: ProjectConfig = toml::from_str(toml).unwrap();
        let body_parts = project.engine.inference.unwrap().body_parts.unwrap();

        assert_eq!(body_parts.overlay_mode, BodyPartsOverlayMode::Mask);
        assert!(body_parts.overlay_mode.shows_mask());
        assert!(!body_parts.overlay_mode.shows_grid());
        assert!(!body_parts.overlay_mode.shows_polygons());
    }

    #[test]
    fn rejects_unknown_body_parts_overlay_mode() {
        let toml = r#"
            [engine.inference.body_parts]
            overlay_mode = "dense-mask"
        "#;

        assert!(toml::from_str::<ProjectConfig>(toml).is_err());
    }
}
