use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{CanvasId, Revision, SessionId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamRunState {
    Missing,
    Configured,
    Starting,
    Live,
    Stopping,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionDescriptor {
    pub id: SessionId,
    pub label: String,
    pub revision: Revision,
    pub canvases: Vec<CanvasId>,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ContractError {
    #[error("revision mismatch: expected {expected:?}, actual {actual:?}")]
    RevisionMismatch {
        expected: Revision,
        actual: Revision,
    },
    #[error("not found: {0}")]
    NotFound(String),
    #[error("invalid command: {0}")]
    InvalidCommand(String),
}
