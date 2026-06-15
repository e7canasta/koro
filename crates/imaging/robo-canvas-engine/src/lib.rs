use robo_contracts::{
    CanvasCommand, CanvasDiagnostics, CanvasId, CanvasLayer, CanvasSnapshot, CanvasTool,
    ContractError, Detection2D, DetectionSet, FillStyle, FrameRef, GeometryRule, ImagePoint,
    OverlayPrimitive, Revision, RuleSet, Rgba, Selection, StreamId, StrokeStyle, Viewport2D,
};
use std::collections::HashMap;

pub trait CanvasEngine: std::fmt::Debug {
    fn canvas_id(&self) -> CanvasId;
    fn bound_stream(&self) -> Option<StreamId>;
    fn revision(&self) -> Revision;
    fn apply(&mut self, command: CanvasCommand) -> Result<Revision, ContractError>;
    fn publish_frame(&mut self, frame: FrameRef) -> Option<Revision>;
    fn publish_rules(&mut self, rules: RuleSet) -> Option<Revision>;
    fn publish_detections(&mut self, detections: DetectionSet) -> Option<Revision>;
    fn set_diagnostics(&mut self, diagnostics: CanvasDiagnostics);
    fn snapshot(&self) -> CanvasSnapshot;
}

#[derive(Debug, Clone)]
pub struct CanvasState {
    canvas_id: CanvasId,
    revision: Revision,
    bound_stream: Option<StreamId>,
    active_tool: CanvasTool,
    frame: Option<FrameRef>,
    viewport: Option<Viewport2D>,
    rules: Option<RuleSet>,
    detections: Option<DetectionSet>,
    selection: Selection,
    hover: Selection,
    diagnostics: CanvasDiagnostics,
    class_visibility: HashMap<String, bool>,
}

impl CanvasState {
    pub fn new(canvas_id: CanvasId) -> Self {
        Self {
            canvas_id,
            revision: Revision::ZERO,
            bound_stream: None,
            active_tool: CanvasTool::Select,
            frame: None,
            viewport: None,
            rules: None,
            detections: None,
            selection: Selection::None,
            hover: Selection::None,
            diagnostics: CanvasDiagnostics::default(),
            class_visibility: HashMap::new(),
        }
    }

    fn layers(&self) -> Vec<CanvasLayer> {
        let mut layers = Vec::new();

        if let Some(rules) = &self.rules {
            layers.push(CanvasLayer {
                id: "rules".into(),
                label: "Rules".into(),
                visible: true,
                primitives: rules.rules.iter().flat_map(rule_to_primitives).collect(),
            });
        }

        if let Some(detections) = &self.detections {
            let mut primitives: Vec<OverlayPrimitive> = Vec::new();

            for detection in &detections.detections {
                let visible = self
                    .class_visibility
                    .get(&detection.class_label)
                    .copied()
                    .unwrap_or(true);
                if !visible {
                    continue;
                }

                primitives.push(OverlayPrimitive::Rect {
                    id: format!("detection:{:?}", detection.id),
                    rect: detection.bbox,
                    stroke: StrokeStyle {
                        color: Rgba::AMBER,
                        width_px: 1.0,
                    },
                    fill: None,
                });

                if !detection.keypoints.is_empty() {
                    primitives.extend(keypoint_primitives(detection));
                }
            }

            layers.push(CanvasLayer {
                id: "detections".into(),
                label: "Detections".into(),
                visible: true,
                primitives,
            });
        }

        layers
    }

    fn ensure_canvas(&self, canvas_id: CanvasId) -> Result<(), ContractError> {
        if canvas_id == self.canvas_id {
            Ok(())
        } else {
            Err(ContractError::InvalidCommand("canvas id mismatch".into()))
        }
    }

    fn bump(&mut self) -> Result<Revision, ContractError> {
        Ok(self.bump_no_fail())
    }

    fn bump_no_fail(&mut self) -> Revision {
        self.revision = self.revision.next();
        self.revision
    }
}

impl CanvasEngine for CanvasState {
    fn canvas_id(&self) -> CanvasId {
        self.canvas_id
    }

    fn bound_stream(&self) -> Option<StreamId> {
        self.bound_stream
    }

    fn revision(&self) -> Revision {
        self.revision
    }

    fn apply(&mut self, command: CanvasCommand) -> Result<Revision, ContractError> {
        match command {
            CanvasCommand::BindStream {
                canvas_id,
                stream_id,
            } => {
                self.ensure_canvas(canvas_id)?;
                self.bound_stream = Some(stream_id);
            }
            CanvasCommand::SetTool { canvas_id, tool } => {
                self.ensure_canvas(canvas_id)?;
                self.active_tool = tool;
            }
            CanvasCommand::SetViewport {
                canvas_id,
                viewport,
            } => {
                self.ensure_canvas(canvas_id)?;
                self.viewport = Some(viewport);
            }
            CanvasCommand::SetSelection {
                canvas_id,
                selection,
            } => {
                self.ensure_canvas(canvas_id)?;
                self.selection = selection;
            }
            CanvasCommand::SetClassVisibility {
                canvas_id,
                class_label,
                visible,
            } => {
                self.ensure_canvas(canvas_id)?;
                self.class_visibility.insert(class_label, visible);
            }
        }

        self.bump()
    }

    fn publish_frame(&mut self, frame: FrameRef) -> Option<Revision> {
        if self
            .bound_stream
            .is_some_and(|stream_id| stream_id != frame.stream_id)
        {
            return None;
        }
        self.bound_stream.get_or_insert(frame.stream_id);
        if self.viewport.is_none() {
            self.viewport = Some(Viewport2D::fit(frame.size));
        }
        self.frame = Some(frame);
        Some(self.bump_no_fail())
    }

    fn publish_rules(&mut self, rules: RuleSet) -> Option<Revision> {
        if self
            .bound_stream
            .is_some_and(|stream_id| stream_id != rules.stream_id)
        {
            return None;
        }
        self.bound_stream.get_or_insert(rules.stream_id);
        self.rules = Some(rules);
        Some(self.bump_no_fail())
    }

    fn publish_detections(&mut self, detections: DetectionSet) -> Option<Revision> {
        if self
            .bound_stream
            .is_some_and(|stream_id| stream_id != detections.stream_id)
        {
            return None;
        }
        self.bound_stream.get_or_insert(detections.stream_id);
        self.detections = Some(detections);
        Some(self.bump_no_fail())
    }

    fn set_diagnostics(&mut self, diagnostics: CanvasDiagnostics) {
        self.diagnostics = diagnostics;
        self.bump_no_fail();
    }

    fn snapshot(&self) -> CanvasSnapshot {
        CanvasSnapshot {
            canvas_id: self.canvas_id,
            revision: self.revision,
            active_tool: self.active_tool,
            frame: self.frame.clone(),
            viewport: self.viewport,
            layers: self.layers(),
            selection: self.selection.clone(),
            hover: self.hover.clone(),
            diagnostics: self.diagnostics.clone(),
        }
    }
}

fn rule_to_primitives(rule: &GeometryRule) -> Vec<OverlayPrimitive> {
    match rule {
        GeometryRule::Zone(zone) => vec![OverlayPrimitive::Polygon {
            id: format!("rule:{:?}", zone.id),
            points: zone.vertices.clone(),
            stroke: StrokeStyle {
                color: zone.style.stroke,
                width_px: zone.style.stroke_width_px,
            },
            fill: zone.style.fill.map(|color| FillStyle { color }),
        }],
        GeometryRule::Tripwire(line) => vec![OverlayPrimitive::Polyline {
            id: format!("rule:{:?}", line.id),
            points: vec![line.a, line.b],
            closed: false,
            stroke: StrokeStyle {
                color: line.style.stroke,
                width_px: line.style.stroke_width_px,
            },
        }],
    }
}

// ── Keypoint rendering ──

const KP_POINT_RADIUS: f32 = 3.0;
const KP_SKELETON_COLOR: Rgba = Rgba {
    r: 0,
    g: 255,
    b: 128,
    a: 180,
};
const KP_POINT_FILL: Rgba = Rgba {
    r: 0,
    g: 255,
    b: 128,
    a: 220,
};

const SKELETON_EDGES: &[(&str, &str)] = &[
    ("nose", "left_eye"),
    ("nose", "right_eye"),
    ("left_eye", "left_ear"),
    ("right_eye", "right_ear"),
    ("left_shoulder", "right_shoulder"),
    ("left_shoulder", "left_elbow"),
    ("right_shoulder", "right_elbow"),
    ("left_elbow", "left_wrist"),
    ("right_elbow", "right_wrist"),
    ("left_shoulder", "left_hip"),
    ("right_shoulder", "right_hip"),
    ("left_hip", "right_hip"),
    ("left_hip", "left_knee"),
    ("right_hip", "right_knee"),
    ("left_knee", "left_ankle"),
    ("right_knee", "right_ankle"),
];

fn keypoint_primitives(detection: &Detection2D) -> Vec<OverlayPrimitive> {
    let mut out = Vec::new();

    let kps: HashMap<&str, (&ImagePoint, f32)> = detection
        .keypoints
        .iter()
        .filter(|kp| kp.confidence > 0.0)
        .map(|kp| (kp.label.as_str(), (&kp.point, kp.confidence)))
        .collect();

    if kps.is_empty() {
        return out;
    }

    for &(a_name, b_name) in SKELETON_EDGES {
        if let (Some(&(a_pt, a_conf)), Some(&(b_pt, b_conf))) = (kps.get(a_name), kps.get(b_name)) {
            let edge_conf = (a_conf + b_conf) / 2.0;
            let alpha = (0.3 + edge_conf * 0.7).clamp(0.0, 1.0);
            out.push(OverlayPrimitive::Polyline {
                id: format!("skel:{:?}:{a_name}-{b_name}", detection.id),
                points: vec![*a_pt, *b_pt],
                closed: false,
                stroke: StrokeStyle {
                    color: Rgba {
                        a: (255.0 * alpha).round() as u8,
                        ..KP_SKELETON_COLOR
                    },
                    width_px: 0.8,
                },
            });
        }
    }

    for kp in &detection.keypoints {
        if kp.confidence <= 0.0 {
            continue;
        }
        let alpha = (0.25 + kp.confidence * 0.75).clamp(0.0, 1.0);
        out.push(OverlayPrimitive::Point {
            id: format!("kp:{:?}:{}", detection.id, kp.label),
            point: kp.point,
            radius_px: KP_POINT_RADIUS,
            fill: FillStyle {
                color: Rgba {
                    a: (255.0 * alpha).round() as u8,
                    ..KP_POINT_FILL
                },
            },
        });
    }

    out
}
