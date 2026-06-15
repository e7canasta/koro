use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct SceneInferenceConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_scene_model_path")]
    pub model_path: String,
    #[serde(default)]
    pub classes_path: Option<String>,
    #[serde(default)]
    pub colors_path: Option<String>,
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    #[serde(default = "default_mask_min_confidence")]
    pub mask_min_confidence: f32,
    #[serde(default = "default_include_classes")]
    pub include_classes: Vec<String>,
    /// Run scene inference every N source frames (1 = every frame).
    #[serde(default = "default_scene_infer_every")]
    pub infer_every_n_frames: u32,
}

impl Default for SceneInferenceConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            model_path: default_scene_model_path(),
            classes_path: None,
            colors_path: None,
            opacity: default_opacity(),
            mask_min_confidence: default_mask_min_confidence(),
            include_classes: default_include_classes(),
            infer_every_n_frames: default_scene_infer_every(),
        }
    }
}

fn default_scene_model_path() -> String {
    "models/FCN-ResNet18-SUN-RGBD-640x512/fcn_resnet18.onnx".into()
}

fn default_opacity() -> f32 {
    0.35
}

fn default_mask_min_confidence() -> f32 {
    0.45
}

fn default_include_classes() -> Vec<String> {
    vec![
        "floor".into(),
        "bed/pillow".into(),
        "chair".into(),
        "sofa".into(),
        "table".into(),
    ]
}
fn default_scene_infer_every() -> u32 {
    6
}

#[cfg(test)]
mod tests {
    use crate::ProjectConfig;

    #[test]
    fn parses_scene_config_with_defaults() {
        let toml = r#"
            [engine.inference]
            model_path = "models/yolov8.onnx"

            [engine.inference.scene]
            enabled = true
        "#;

        let project: ProjectConfig = toml::from_str(toml).unwrap();
        let scene = project.engine.inference.unwrap().scene.unwrap();

        assert!(scene.enabled);
        assert_eq!(
            scene.model_path,
            "models/FCN-ResNet18-SUN-RGBD-640x512/fcn_resnet18.onnx"
        );
        assert!((scene.opacity - 0.35).abs() < 0.001);
        assert!((scene.mask_min_confidence - 0.45).abs() < 0.001);
        assert_eq!(
            scene.include_classes,
            vec!["floor", "bed/pillow", "chair", "sofa", "table"]
        );
    }

    #[test]
    fn parses_scene_include_classes() {
        let toml = r#"
            [engine.inference.scene]
            enabled = true
            include_classes = ["chair", "bed/pillow"]
        "#;

        let project: ProjectConfig = toml::from_str(toml).unwrap();
        let scene = project.engine.inference.unwrap().scene.unwrap();

        assert_eq!(scene.include_classes, vec!["chair", "bed/pillow"]);
    }
}
