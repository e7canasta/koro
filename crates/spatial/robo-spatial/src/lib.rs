mod cell_id;
pub use cell_id::GridCellId;

/// Pure spatial configuration for a grid — no rendering concerns.
///
/// This is what a headless tool, a CLI, or a server-side processor needs
/// to reason about spatial subdivision. Color, style, and rendering live
/// in `robo-overlay-canvas` as `GridRenderConfig`.
#[derive(Clone, Debug)]
pub struct GridSpatialConfig {
    pub grid_id: u8,
    pub cell_size: u32,
    pub levels: Vec<u32>,
    pub encode_level: u8,
}

impl Default for GridSpatialConfig {
    fn default() -> Self {
        Self {
            grid_id: 0,
            cell_size: 32,
            levels: vec![32, 64, 128, 256, 512],
            encode_level: 0,
        }
    }
}

impl GridSpatialConfig {
    pub fn next_level(&self, current: u32) -> u32 {
        let pos = self.levels.iter().position(|&l| l == current);
        match pos {
            Some(i) if i + 1 < self.levels.len() => self.levels[i + 1],
            _ => self.levels[0],
        }
    }

    pub fn label(&self) -> String {
        format!("{}px", self.cell_size)
    }
}

/// A region of interest defined by grid cells — no color, no rendering.
///
/// Color lives in `robo-overlay-canvas` as `FocusZoneRender`.
#[derive(Clone, Debug)]
pub struct FocusZone {
    pub id: String,
    pub label: String,
    pub cells: Vec<GridCellId>,
}
