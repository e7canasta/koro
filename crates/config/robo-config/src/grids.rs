use serde::Deserialize;

// ── Grid system config ──

#[derive(Debug, Clone, Deserialize)]
pub struct GridSystemConfig {
    pub id: String,
    #[serde(default = "default_grid_label")]
    pub label: String,
    #[serde(default)]
    pub style: GridStyleConfig,
    #[serde(default = "default_grid_cell_size")]
    pub cell_size: u32,
    #[serde(default = "default_grid_color")]
    pub color: String,
    #[serde(default = "default_grid_levels")]
    pub levels: Vec<u32>,
    #[serde(default)]
    pub encode_level: Option<u8>,
}

#[derive(Debug, Clone, Copy, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum GridStyleConfig {
    #[default]
    Square,
}

fn default_grid_label() -> String {
    "Grid".into()
}

fn default_grid_cell_size() -> u32 {
    32
}

fn default_grid_color() -> String {
    "#ffffff59".into()
}

fn default_grid_levels() -> Vec<u32> {
    vec![32, 64, 128, 256, 512]
}

// ── Focus zone config ──

#[derive(Debug, Clone, Deserialize)]
pub struct FocusZoneConfig {
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub grid: Option<String>,
    #[serde(default)]
    pub cells: Vec<String>,
    #[serde(default = "default_focus_color")]
    pub color: String,
}

fn default_focus_color() -> String {
    "#ff000030".into()
}

pub fn parse_grid_color(hex: &str) -> Option<[u8; 4]> {
    let hex = hex.trim_start_matches('#');
    if hex.len() == 6 {
        Some([
            u8::from_str_radix(&hex[0..2], 16).ok()?,
            u8::from_str_radix(&hex[2..4], 16).ok()?,
            u8::from_str_radix(&hex[4..6], 16).ok()?,
            255u8,
        ])
    } else if hex.len() == 8 {
        Some([
            u8::from_str_radix(&hex[0..2], 16).ok()?,
            u8::from_str_radix(&hex[2..4], 16).ok()?,
            u8::from_str_radix(&hex[4..6], 16).ok()?,
            u8::from_str_radix(&hex[6..8], 16).ok()?,
        ])
    } else {
        None
    }
}
