mod body_parts;
mod color;
mod draw;
mod grid;

use body_parts::draw_body_part_cells;
use draw::{compute_display_rect, draw_image_dim, draw_layers};
use grid::draw_grid;

pub use body_parts::BodyPartCellRender;
pub use robo_spatial::GridCellId;

use gpui::{Bounds, Hsla, Pixels, Point, Styled, canvas, px};
use robo_contracts::canvas::{CanvasLayer, OverlayPrimitive};
use robo_contracts::geometry::{ImagePoint, ImageRect, ImageSize, Rgba};
use robo_spatial::{FocusZone, GridSpatialConfig};

pub use color::r8_to_hsla;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GridStyle {
    Square,
}

impl GridStyle {
    pub fn label(&self) -> &'static str {
        match self {
            GridStyle::Square => "sq",
        }
    }
}

/// Rendering layer for a grid — wraps spatial config with style and color.
#[derive(Clone, Debug)]
pub struct GridRenderConfig {
    pub spatial: GridSpatialConfig,
    pub style: GridStyle,
    pub color: Hsla,
}

impl Default for GridRenderConfig {
    fn default() -> Self {
        Self {
            spatial: GridSpatialConfig::default(),
            style: GridStyle::Square,
            color: gpui::hsla(0.0, 0.0, 1.0, 0.35),
        }
    }
}

impl GridRenderConfig {
    pub fn next_level(&self, current: u32) -> u32 {
        self.spatial.next_level(current)
    }

    pub fn label(&self) -> String {
        format!("{}px {}", self.spatial.cell_size, self.style.label())
    }
}

/// Rendering layer for a focus zone — wraps spatial zone with display color.
#[derive(Clone, Debug)]
pub struct FocusZoneRender {
    pub zone: FocusZone,
    pub color: Hsla,
}

#[derive(Clone)]
pub struct OverlayState {
    pub layers: Vec<CanvasLayer>,
    pub source_size: ImageSize,
    pub grid: GridRenderConfig,
    pub focus_zones: Vec<FocusZoneRender>,
}

impl OverlayState {
    pub fn new(source_size: ImageSize) -> Self {
        Self {
            layers: Vec::new(),
            source_size,
            grid: GridRenderConfig::default(),
            focus_zones: Vec::new(),
        }
    }

    pub fn set_layers(&mut self, layers: Vec<CanvasLayer>) {
        self.layers = layers;
    }

    pub fn add_demo_layer(&mut self) {
        use robo_contracts::canvas::{FillStyle, StrokeStyle};

        let red = Rgba {
            r: 220,
            g: 50,
            b: 50,
            a: 180,
        };
        let green = Rgba {
            r: 50,
            g: 220,
            b: 50,
            a: 255,
        };
        let white = Rgba {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        };

        self.layers.push(CanvasLayer {
            id: "demo".into(),
            label: "Demo".into(),
            visible: true,
            primitives: vec![
                OverlayPrimitive::Rect {
                    id: "demo-rect".into(),
                    rect: ImageRect {
                        min: ImagePoint::new_normalized(0.3, 0.3),
                        max: ImagePoint::new_normalized(0.7, 0.7),
                    },
                    stroke: StrokeStyle {
                        color: green,
                        width_px: 3.0,
                    },
                    fill: Some(FillStyle { color: red }),
                },
                OverlayPrimitive::Label {
                    id: "demo-label-top".into(),
                    anchor: ImagePoint::new_normalized(0.5, 0.25),
                    text: "OVERLAY ACTIVE".into(),
                    color: white,
                },
                OverlayPrimitive::Label {
                    id: "demo-label-bot".into(),
                    anchor: ImagePoint::new_normalized(0.5, 0.8),
                    text: "rect • label • path".into(),
                    color: white,
                },
                OverlayPrimitive::Polyline {
                    id: "demo-line".into(),
                    points: vec![
                        ImagePoint::new_normalized(0.15, 0.15),
                        ImagePoint::new_normalized(0.85, 0.15),
                        ImagePoint::new_normalized(0.85, 0.85),
                        ImagePoint::new_normalized(0.15, 0.85),
                    ],
                    closed: true,
                    stroke: StrokeStyle {
                        color: Rgba {
                            r: 100,
                            g: 100,
                            b: 255,
                            a: 200,
                        },
                        width_px: 2.0,
                    },
                },
                OverlayPrimitive::Point {
                    id: "demo-pt1".into(),
                    point: ImagePoint::new_normalized(0.5, 0.5),
                    radius_px: 6.0,
                    fill: FillStyle { color: green },
                },
            ],
        });
    }
}

pub type CellCoord = (u32, u32);

/// Drawing flags and state for a single overlay-canvas render pass.
/// Extracted when `overlay_canvas` crossed 8 params (Torvalds threshold).
pub struct CanvasParams {
    pub show_grid: bool,
    pub grid_opacity: f32,
    pub show_focus_zones: bool,
    pub focus_zones_opacity: f32,
    pub show_layers: bool,
    pub hover_position: Option<Point<Pixels>>,
    pub show_focus_dim: bool,
    pub focus_dim_opacity: f32,
    pub focus_dim_base_alpha: f32,
    pub focus_dim_color: Hsla,
    pub cells_with_detections: Vec<CellCoord>,
    pub body_part_cells: Vec<BodyPartCellRender>,
    pub body_parts_opacity: f32,
    pub thermal_pose_layer: Option<CanvasLayer>,
    pub thermal_pose_dim_opacity: f32,
    pub anon_layer: Option<CanvasLayer>,
    pub flash_layer: Option<CanvasLayer>,
}

pub fn overlay_canvas(state: &OverlayState, params: CanvasParams) -> impl gpui::IntoElement {
    let layers = state.layers.clone();
    let source_size = state.source_size;
    let grid = state.grid.clone();
    let focus_zones = state.focus_zones.clone();

    canvas(
        move |_bounds, _window, _cx| {},
        move |bounds, _, window, cx| {
            if params.thermal_pose_dim_opacity > 0.0 {
                draw_image_dim(bounds, source_size, params.thermal_pose_dim_opacity, window);
            }
            if params.show_layers {
                draw_layers(bounds, &layers, source_size, window, cx);
            }
            if let Some(layer) = &params.thermal_pose_layer {
                draw_layers(bounds, std::slice::from_ref(layer), source_size, window, cx);
            }
            if let Some(layer) = &params.anon_layer {
                draw_layers(bounds, std::slice::from_ref(layer), source_size, window, cx);
            }
            if let Some(layer) = &params.flash_layer {
                draw_layers(bounds, std::slice::from_ref(layer), source_size, window, cx);
            }
            if params.show_focus_dim && params.focus_dim_opacity > 0.0 {
                crate::grid::draw_focus_dim(
                    bounds,
                    source_size,
                    &grid,
                    params.focus_dim_opacity,
                    params.focus_dim_base_alpha,
                    params.focus_dim_color,
                    &params.cells_with_detections,
                    window,
                );
            }
            if !params.body_part_cells.is_empty() && params.body_parts_opacity > 0.0 {
                draw_body_part_cells(
                    bounds,
                    source_size,
                    &params.body_part_cells,
                    params.body_parts_opacity,
                    window,
                );
            }
            if params.show_grid {
                let hover_cell = params
                    .hover_position
                    .map(|pos| {
                        let rel = Point {
                            x: pos.x - bounds.origin.x,
                            y: pos.y - bounds.origin.y,
                        };
                        source_pixel_from_canvas_point(rel, bounds, source_size)
                    })
                    .flatten();
                draw_grid(
                    bounds,
                    source_size,
                    &grid,
                    &focus_zones,
                    params.show_focus_zones,
                    params.focus_zones_opacity,
                    params.grid_opacity,
                    hover_cell,
                    window,
                );
            }
        },
    )
    .size_full()
}

pub fn source_pixel_from_canvas_point(
    canvas_pos: Point<Pixels>,
    bounds: Bounds<Pixels>,
    src: ImageSize,
) -> Option<(u32, u32)> {
    if src.width == 0 || src.height == 0 {
        return None;
    }
    if bounds.size.width <= px(0.0) || bounds.size.height <= px(0.0) {
        return None;
    }
    let display = compute_display_rect(bounds, src);
    let norm_x = ((canvas_pos.x / px(1.0)) - display.offset_x) / display.draw_w;
    let norm_y = ((canvas_pos.y / px(1.0)) - display.offset_y) / display.draw_h;
    if norm_x >= 0.0 && norm_x <= 1.0 && norm_y >= 0.0 && norm_y <= 1.0 {
        Some((
            (norm_x * src.width as f32) as u32,
            (norm_y * src.height as f32) as u32,
        ))
    } else {
        None
    }
}
