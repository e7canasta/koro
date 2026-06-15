use std::collections::HashMap;

use robo_contracts::{
    ContractError, FrameRef, StreamCommand, StreamDescriptor, StreamHealth, StreamId,
};

#[derive(Debug, Default)]
pub struct StreamEngine {
    streams: HashMap<StreamId, StreamDescriptor>,
    health: HashMap<StreamId, StreamHealth>,
    latest_frames: HashMap<StreamId, FrameRef>,
}

impl StreamEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn apply(&mut self, command: StreamCommand) -> Result<Option<FrameRef>, ContractError> {
        match command {
            StreamCommand::Register(descriptor) => {
                self.health.entry(descriptor.id).or_insert(StreamHealth {
                    stream_id: descriptor.id,
                    connected: false,
                    observed_fps: 0.0,
                    last_frame_id: None,
                    message: Some("registered".into()),
                });
                self.streams.insert(descriptor.id, descriptor);
                Ok(None)
            }
            StreamCommand::Start(stream_id) => {
                let health = self.health_mut(stream_id)?;
                health.connected = true;
                health.message = Some("started".into());
                Ok(None)
            }
            StreamCommand::Stop(stream_id) => {
                let health = self.health_mut(stream_id)?;
                health.connected = false;
                health.message = Some("stopped".into());
                Ok(None)
            }
            StreamCommand::SetPreviewFps { stream_id, fps } => {
                let Some(descriptor) = self.streams.get_mut(&stream_id) else {
                    return Err(ContractError::NotFound(format!("stream {stream_id:?}")));
                };
                descriptor.target_preview_fps = fps.max(0.1);
                Ok(None)
            }
            StreamCommand::PublishFrame(frame) => {
                let health = self.health.entry(frame.stream_id).or_insert(StreamHealth {
                    stream_id: frame.stream_id,
                    connected: true,
                    observed_fps: 0.0,
                    last_frame_id: None,
                    message: None,
                });
                health.connected = true;
                health.last_frame_id = Some(frame.frame_id);
                self.latest_frames.insert(frame.stream_id, frame.clone());
                Ok(Some(frame))
            }
        }
    }

    pub fn stream(&self, stream_id: StreamId) -> Option<&StreamDescriptor> {
        self.streams.get(&stream_id)
    }

    pub fn health(&self, stream_id: StreamId) -> Option<&StreamHealth> {
        self.health.get(&stream_id)
    }

    pub fn latest_frame(&self, stream_id: StreamId) -> Option<&FrameRef> {
        self.latest_frames.get(&stream_id)
    }

    fn health_mut(&mut self, stream_id: StreamId) -> Result<&mut StreamHealth, ContractError> {
        self.health
            .get_mut(&stream_id)
            .ok_or_else(|| ContractError::NotFound(format!("stream {stream_id:?}")))
    }
}
