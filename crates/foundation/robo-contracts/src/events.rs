use serde::{Deserialize, Serialize};

use crate::{
    CanvasSnapshot, CommandId, FrameRef, GeometryEvaluation, ModelHealth, Revision, StreamHealth,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EngineEvent {
    CommandAccepted {
        command_id: CommandId,
        revision: Revision,
    },
    CommandRejected {
        command_id: CommandId,
        reason: String,
    },
    FramePublished(FrameRef),
    CanvasPublished(CanvasSnapshot),
    GeometryEvaluated(GeometryEvaluation),
    StreamHealth(StreamHealth),
    ModelHealth(ModelHealth),
}
