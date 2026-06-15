use serde::{Deserialize, Serialize};

use crate::{
    CanvasId, CanvasTool, CommandId, DetectionSet, FrameRef, ImagePoint, Revision, RuleId, RuleSet,
    Selection, StreamDescriptor, StreamId, Viewport2D,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommandEnvelope {
    pub id: CommandId,
    pub expected_revision: Option<Revision>,
    pub origin: CommandOrigin,
    pub command: RoboCommand,
}

impl CommandEnvelope {
    pub fn new(origin: CommandOrigin, command: RoboCommand) -> Self {
        Self {
            id: CommandId::new(),
            expected_revision: None,
            origin,
            command,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CommandOrigin {
    Ui { actor: String },
    Engine { name: String },
    Script { name: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RoboCommand {
    Stream(StreamCommand),
    Inference(InferenceCommand),
    Geometry(GeometryCommand),
    Canvas(CanvasCommand),
    Session(SessionCommand),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StreamCommand {
    Register(StreamDescriptor),
    Start(StreamId),
    Stop(StreamId),
    SetPreviewFps { stream_id: StreamId, fps: f32 },
    PublishFrame(FrameRef),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum InferenceCommand {
    PublishDetections(DetectionSet),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GeometryCommand {
    SetRuleSet(RuleSet),
    UpsertRule {
        stream_id: StreamId,
        rule: crate::GeometryRule,
    },
    DeleteRule {
        stream_id: StreamId,
        rule_id: RuleId,
    },
    MoveVertex {
        stream_id: StreamId,
        rule_id: RuleId,
        vertex_index: usize,
        point: ImagePoint,
    },
    CommitDraft {
        stream_id: StreamId,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CanvasCommand {
    BindStream {
        canvas_id: CanvasId,
        stream_id: StreamId,
    },
    SetTool {
        canvas_id: CanvasId,
        tool: CanvasTool,
    },
    SetViewport {
        canvas_id: CanvasId,
        viewport: Viewport2D,
    },
    SetSelection {
        canvas_id: CanvasId,
        selection: Selection,
    },
    SetClassVisibility {
        canvas_id: CanvasId,
        class_label: String,
        visible: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SessionCommand {
    CreateCanvas(CanvasId),
    CloseCanvas(CanvasId),
}
