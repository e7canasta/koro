use serde::{Deserialize, Serialize};

use crate::{FrameId, Revision, RuleId, StreamId};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ImageSize {
    pub width: u32,
    pub height: u32,
}

impl ImageSize {
    pub fn aspect_ratio(self) -> f32 {
        if self.height == 0 {
            1.0
        } else {
            self.width as f32 / self.height as f32
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ImagePoint {
    pub x: f32,
    pub y: f32,
}

impl ImagePoint {
    pub fn new_normalized(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn clamp01(self) -> Self {
        Self {
            x: self.x.clamp(0.0, 1.0),
            y: self.y.clamp(0.0, 1.0),
        }
    }

    pub fn to_pixel(self, size: ImageSize) -> PixelPoint {
        PixelPoint {
            x: self.x * size.width as f32,
            y: self.y * size.height as f32,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PixelPoint {
    pub x: f32,
    pub y: f32,
}

impl PixelPoint {
    pub fn to_normalized(self, size: ImageSize) -> ImagePoint {
        ImagePoint {
            x: if size.width == 0 {
                0.0
            } else {
                self.x / size.width as f32
            },
            y: if size.height == 0 {
                0.0
            } else {
                self.y / size.height as f32
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ImageRect {
    pub min: ImagePoint,
    pub max: ImagePoint,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const GREEN: Self = Self {
        r: 72,
        g: 199,
        b: 116,
        a: 255,
    };
    pub const BLUE: Self = Self {
        r: 82,
        g: 146,
        b: 255,
        a: 255,
    };
    pub const AMBER: Self = Self {
        r: 236,
        g: 176,
        b: 62,
        a: 255,
    };
    pub const RED: Self = Self {
        r: 232,
        g: 88,
        b: 88,
        a: 255,
    };
    pub const WHITE: Self = Self {
        r: 245,
        g: 245,
        b: 245,
        a: 255,
    };
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuleStyle {
    pub stroke: Rgba,
    pub fill: Option<Rgba>,
    pub stroke_width_px: f32,
}

impl Default for RuleStyle {
    fn default() -> Self {
        Self {
            stroke: Rgba::GREEN,
            fill: Some(Rgba {
                a: 40,
                ..Rgba::GREEN
            }),
            stroke_width_px: 2.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZonePolygon {
    pub id: RuleId,
    pub label: String,
    pub vertices: Vec<ImagePoint>,
    pub enabled: bool,
    pub style: RuleStyle,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TripwireLine {
    pub id: RuleId,
    pub label: String,
    pub a: ImagePoint,
    pub b: ImagePoint,
    pub enabled: bool,
    pub style: RuleStyle,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GeometryRule {
    Zone(ZonePolygon),
    Tripwire(TripwireLine),
}

impl GeometryRule {
    pub fn id(&self) -> RuleId {
        match self {
            GeometryRule::Zone(rule) => rule.id,
            GeometryRule::Tripwire(rule) => rule.id,
        }
    }

    pub fn enabled(&self) -> bool {
        match self {
            GeometryRule::Zone(rule) => rule.enabled,
            GeometryRule::Tripwire(rule) => rule.enabled,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuleSet {
    pub stream_id: StreamId,
    pub revision: Revision,
    pub rules: Vec<GeometryRule>,
}

impl RuleSet {
    pub fn empty(stream_id: StreamId) -> Self {
        Self {
            stream_id,
            revision: Revision::ZERO,
            rules: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeometryEvaluation {
    pub stream_id: StreamId,
    pub frame_id: FrameId,
    pub rule_revision: Revision,
    pub hits: Vec<RuleHit>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuleHit {
    pub rule_id: RuleId,
    pub subject: String,
    pub confidence: f32,
}
