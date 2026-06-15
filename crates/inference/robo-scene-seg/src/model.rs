use std::path::{Path, PathBuf};

use ndarray::Dimension;

use crate::metadata::{load_scene_classes, load_scene_colors};
use crate::postprocess::postprocess_scene_logits;
use crate::preprocess::preprocess_bgra;
use crate::types::{SceneSegColor, SceneSegmentation};

#[derive(Clone, Debug)]
pub struct SceneSegModelPaths {
    pub model_path: PathBuf,
    pub classes_path: Option<PathBuf>,
    pub colors_path: Option<PathBuf>,
}

impl SceneSegModelPaths {
    pub fn new(model_path: impl Into<PathBuf>) -> Self {
        Self {
            model_path: model_path.into(),
            classes_path: None,
            colors_path: None,
        }
    }

    fn resolved_classes_path(&self) -> PathBuf {
        self.classes_path
            .clone()
            .unwrap_or_else(|| sibling_path(&self.model_path, "classes.txt"))
    }

    fn resolved_colors_path(&self) -> PathBuf {
        self.colors_path
            .clone()
            .unwrap_or_else(|| sibling_path(&self.model_path, "colors.txt"))
    }
}

pub struct SceneSegModel {
    session: ort::session::Session,
    input_name: String,
    model_w: u32,
    model_h: u32,
    classes: Vec<String>,
    colors: Vec<SceneSegColor>,
}

impl SceneSegModel {
    pub fn new(model_path: impl AsRef<Path>) -> anyhow::Result<Self> {
        Self::with_paths(SceneSegModelPaths::new(model_path.as_ref()))
    }

    pub fn with_paths(paths: SceneSegModelPaths) -> anyhow::Result<Self> {
        let resolved_model =
            std::fs::canonicalize(&paths.model_path).unwrap_or_else(|_| paths.model_path.clone());
        tracing::info!("loading scene ONNX model: {}", resolved_model.display());

        let classes = load_scene_classes(paths.resolved_classes_path())?;
        let colors = load_scene_colors(paths.resolved_colors_path(), classes.len())?;

        let session = ort::session::Session::builder()?.commit_from_file(&resolved_model)?;
        let inputs = session.inputs();
        let input = &inputs[0];
        let input_name = input.name().to_string();

        let (model_h, model_w) = if let Some(shape) = input.dtype().tensor_shape() {
            let dims = shape.to_ixdyn();
            if dims.ndim() >= 4 {
                (dims[2] as u32, dims[3] as u32)
            } else {
                (512, 640)
            }
        } else {
            (512, 640)
        };

        if !matches!((model_w, model_h), (640, 512) | (512, 400)) {
            tracing::warn!(
                "scene model input is {}x{}, expected known SUN-RGBD variants 640x512 or 512x400",
                model_w,
                model_h
            );
        }

        tracing::info!(
            "scene model loaded: input={} h={} w={} classes={}",
            input_name,
            model_h,
            model_w,
            classes.len()
        );

        Ok(Self {
            session,
            input_name,
            model_w,
            model_h,
            classes,
            colors,
        })
    }

    pub fn model_id(&self) -> &'static str {
        "fcn-resnet18-sun-rgbd"
    }

    pub fn infer_bgra(
        &mut self,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> anyhow::Result<SceneSegmentation> {
        let tensor = preprocess_bgra(pixels, width, height, self.model_w, self.model_h)?;
        let outputs = self.session.run(ort::inputs![
            self.input_name.as_str() => tensor
        ])?;

        let output = &outputs[0];
        let tensor_ref: ort::value::TensorRef<'_, f32> =
            output.downcast_ref::<ort::value::TensorValueType<f32>>()?;
        let (shape, data) = tensor_ref.try_extract_tensor::<f32>()?;

        postprocess_scene_logits(data, shape, &self.classes, &self.colors)
    }

    pub fn input_size(&self) -> (u32, u32) {
        (self.model_w, self.model_h)
    }

    pub fn classes(&self) -> &[String] {
        &self.classes
    }

    pub fn colors(&self) -> &[SceneSegColor] {
        &self.colors
    }
}

fn sibling_path(model_path: &Path, file_name: &str) -> PathBuf {
    model_path
        .parent()
        .map(|dir| dir.join(file_name))
        .unwrap_or_else(|| PathBuf::from(file_name))
}
