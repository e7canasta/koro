use serde::{Deserialize, Serialize};

use crate::{
    CanvasId, DetectionId, FrameRef, ImagePoint, ImageRect, ImageSize, PixelPoint, Revision, Rgba,
    RuleId,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CanvasTool {
    Select,
    Pan,
    ZonePolygon,
    Tripwire,
    Measure,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Viewport2D {
    pub image_size: ImageSize,
    pub center_px: PixelPoint,
    pub zoom: f32,
}

impl Viewport2D {
    pub fn fit(image_size: ImageSize) -> Self {
        Self {
            center_px: PixelPoint {
                x: image_size.width as f32 / 2.0,
                y: image_size.height as f32 / 2.0,
            },
            image_size,
            zoom: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StrokeStyle {
    pub color: Rgba,
    pub width_px: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FillStyle {
    pub color: Rgba,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum OverlayPrimitive {
    Polyline {
        id: String,
        points: Vec<ImagePoint>,
        closed: bool,
        stroke: StrokeStyle,
    },
    Polygon {
        id: String,
        points: Vec<ImagePoint>,
        stroke: StrokeStyle,
        fill: Option<FillStyle>,
    },
    Point {
        id: String,
        point: ImagePoint,
        radius_px: f32,
        fill: FillStyle,
    },
    Rect {
        id: String,
        rect: ImageRect,
        stroke: StrokeStyle,
        fill: Option<FillStyle>,
    },
    Label {
        id: String,
        anchor: ImagePoint,
        text: String,
        color: Rgba,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CanvasLayer {
    pub id: String,
    pub label: String,
    pub visible: bool,
    pub primitives: Vec<OverlayPrimitive>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Selection {
    None,
    Rule(RuleId),
    RuleVertex { rule_id: RuleId, index: usize },
    Detection(DetectionId),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CanvasDiagnostics {
    pub stream_fps: f32,
    pub inference_fps: f32,
    pub canvas_fps: f32,
    pub message: Option<String>,
}

impl Default for CanvasDiagnostics {
    fn default() -> Self {
        Self {
            stream_fps: 0.0,
            inference_fps: 0.0,
            canvas_fps: 0.0,
            message: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CanvasSnapshot {
    pub canvas_id: CanvasId,
    pub revision: Revision,
    pub active_tool: CanvasTool,
    pub frame: Option<FrameRef>,
    pub viewport: Option<Viewport2D>,
    pub layers: Vec<CanvasLayer>,
    pub selection: Selection,
    pub hover: Selection,
    pub diagnostics: CanvasDiagnostics,
}
