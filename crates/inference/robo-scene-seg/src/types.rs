pub type SceneSegColor = [u8; 4];

#[derive(Clone, Debug, PartialEq)]
pub struct SceneSegmentation {
    pub width: u32,
    pub height: u32,
    pub class_map: Vec<u16>,
    pub confidence_map: Vec<f32>,
    pub classes: Vec<String>,
    pub colors: Vec<SceneSegColor>,
}

impl SceneSegmentation {
    pub fn class_label(&self, class_id: usize) -> String {
        self.classes
            .get(class_id)
            .cloned()
            .unwrap_or_else(|| format!("class_{class_id}"))
    }

    pub fn class_color(&self, class_id: usize) -> SceneSegColor {
        self.colors
            .get(class_id)
            .copied()
            .unwrap_or([128, 128, 128, 255])
    }
}
