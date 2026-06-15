pub type BodyPartColor = [u8; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyPartCropRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BodyPartSegmentation {
    pub width: u32,
    pub height: u32,
    pub class_map: Vec<u16>,
    pub confidence_map: Vec<f32>,
    pub classes: Vec<String>,
    pub colors: Vec<BodyPartColor>,
    pub source_rect: Option<BodyPartCropRect>,
    pub person_rect: Option<BodyPartCropRect>,
}

impl BodyPartSegmentation {
    pub fn class_label(&self, class_id: usize) -> String {
        self.classes
            .get(class_id)
            .cloned()
            .unwrap_or_else(|| format!("class_{class_id}"))
    }

    pub fn class_color(&self, class_id: usize) -> BodyPartColor {
        self.colors
            .get(class_id)
            .copied()
            .unwrap_or([128, 128, 128, 255])
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BodyPartGridCell {
    pub col: u32,
    pub row: u32,
    pub cell_size_px: u32,
    pub class_id: usize,
    pub label: String,
    pub color: BodyPartColor,
    pub coverage: f32,
    pub sample_count: u32,
    pub dominant_count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyPartPolygonPoint {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BodyPartPolygon {
    pub class_id: usize,
    pub label: String,
    pub color: BodyPartColor,
    pub points: Vec<BodyPartPolygonPoint>,
    pub sample_count: u32,
    pub area_px: f32,
}
