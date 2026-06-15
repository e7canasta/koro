//! Stable contracts shared by the editor shell and the runtime engines.
//!
//! Keep this crate free of UI, model runtime, FFmpeg, and GPU dependencies. The
//! types here describe commands and snapshots; transports can evolve underneath.

pub mod canvas;
pub mod commands;
pub mod events;
pub mod geometry;
pub mod ids;
pub mod perception;
pub mod session;
pub mod video;

pub use canvas::*;
pub use commands::*;
pub use events::*;
pub use geometry::*;
pub use ids::*;
pub use perception::*;
pub use session::*;
pub use video::*;
