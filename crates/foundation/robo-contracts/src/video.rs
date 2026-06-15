use serde::{Deserialize, Serialize};

use crate::{FrameId, ImageSize, StreamId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PixelFormat {
    Rgba8,
    Bgra8,
    Nv12,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FrameTransport {
    CpuBuffer { buffer_id: String },
    SharedMemory { name: String, offset: u64, len: u64 },
    ExternalTexture { handle: String },
    EncodedPacket { packet_id: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrameRef {
    pub stream_id: StreamId,
    pub frame_id: FrameId,
    pub timestamp_ns: u64,
    pub size: ImageSize,
    pub pixel_format: PixelFormat,
    pub transport: FrameTransport,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamDescriptor {
    pub id: StreamId,
    pub label: String,
    pub uri: String,
    pub target_preview_fps: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamHealth {
    pub stream_id: StreamId,
    pub connected: bool,
    pub observed_fps: f32,
    pub last_frame_id: Option<FrameId>,
    pub message: Option<String>,
}
