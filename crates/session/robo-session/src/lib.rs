mod bridge;
mod pipeline;

pub use bridge::SessionBridge;
pub use pipeline::{
    FrameContext, FrameOutput, HasDetections, HasFrame, HasFrameMeta, HasGeometryEvaluations,
    InferWorkerConfig, Pipeline, PipelineStage, StreamPresenter, WorkerConfig,
};

use std::collections::HashMap;

use robo_canvas_engine::{CanvasEngine, CanvasState};
use robo_contracts::{
    CanvasCommand, CanvasId, CommandEnvelope, ContractError, EngineEvent, GeometryCommand,
    Revision, RoboCommand, SessionCommand, SessionDescriptor, SessionId, StreamId,
};
use robo_geometry_engine::GeometryEngine;
use robo_inference_engine::InferenceEngine;
use robo_stream_engine::StreamEngine;

#[derive(Debug)]
pub struct RoboSession {
    id: SessionId,
    label: String,
    revision: Revision,
    streams: StreamEngine,
    inference: InferenceEngine,
    geometry: HashMap<StreamId, GeometryEngine>,
    canvases: HashMap<CanvasId, Box<dyn CanvasEngine>>,
}

#[derive(Debug, Clone)]
pub struct SessionUpdate {
    pub revision: Revision,
    pub events: Vec<EngineEvent>,
}

impl RoboSession {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            id: SessionId::new(),
            label: label.into(),
            revision: Revision::ZERO,
            streams: StreamEngine::new(),
            inference: InferenceEngine::new(),
            geometry: HashMap::new(),
            canvases: HashMap::new(),
        }
    }

    pub fn descriptor(&self) -> SessionDescriptor {
        SessionDescriptor {
            id: self.id,
            label: self.label.clone(),
            revision: self.revision,
            canvases: self.canvases.keys().copied().collect(),
        }
    }

    pub fn revision(&self) -> Revision {
        self.revision
    }

    pub fn dispatch(&mut self, envelope: CommandEnvelope) -> SessionUpdate {
        let mut events = Vec::new();

        if let Some(expected) = envelope.expected_revision {
            if expected != self.revision {
                events.push(EngineEvent::CommandRejected {
                    command_id: envelope.id,
                    reason: ContractError::RevisionMismatch {
                        expected,
                        actual: self.revision,
                    }
                    .to_string(),
                });
                return SessionUpdate {
                    revision: self.revision,
                    events,
                };
            }
        }

        match self.apply_command(envelope.command) {
            Ok(mut emitted) => {
                self.revision = self.revision.next();
                events.push(EngineEvent::CommandAccepted {
                    command_id: envelope.id,
                    revision: self.revision,
                });
                events.append(&mut emitted);
            }
            Err(error) => {
                events.push(EngineEvent::CommandRejected {
                    command_id: envelope.id,
                    reason: error.to_string(),
                });
            }
        }

        SessionUpdate {
            revision: self.revision,
            events,
        }
    }

    pub fn canvas(&self, canvas_id: CanvasId) -> Option<&dyn CanvasEngine> {
        self.canvases.get(&canvas_id).map(|b| b.as_ref())
    }

    fn apply_command(&mut self, command: RoboCommand) -> Result<Vec<EngineEvent>, ContractError> {
        match command {
            RoboCommand::Session(command) => self.apply_session(command),
            RoboCommand::Canvas(command) => self.apply_canvas(command),
            RoboCommand::Stream(command) => {
                let maybe_frame = self.streams.apply(command)?;
                let mut events = Vec::new();

                if let Some(frame) = maybe_frame {
                    events.push(EngineEvent::FramePublished(frame.clone()));
                    for canvas in self.canvases.values_mut() {
                        if canvas.publish_frame(frame.clone()).is_some() {
                            events.push(EngineEvent::CanvasPublished(canvas.snapshot()));
                        }
                    }
                }

                Ok(events)
            }
            RoboCommand::Inference(command) => {
                let Some(detections) = self.inference.apply(command) else {
                    return Ok(Vec::new());
                };

                let mut events = Vec::new();
                if let Some(geometry) = self.geometry.get(&detections.stream_id) {
                    events.push(EngineEvent::GeometryEvaluated(
                        geometry.evaluate(&detections),
                    ));
                }

                for canvas in self.canvases.values_mut() {
                    if canvas.publish_detections(detections.clone()).is_some() {
                        events.push(EngineEvent::CanvasPublished(canvas.snapshot()));
                    }
                }

                Ok(events)
            }
            RoboCommand::Geometry(command) => self.apply_geometry(command),
        }
    }

    fn apply_session(
        &mut self,
        command: SessionCommand,
    ) -> Result<Vec<EngineEvent>, ContractError> {
        match command {
            SessionCommand::CreateCanvas(canvas_id) => {
                self.canvases
                    .entry(canvas_id)
                    .or_insert_with(|| Box::new(CanvasState::new(canvas_id)));
                Ok(Vec::new())
            }
            SessionCommand::CloseCanvas(canvas_id) => {
                self.canvases.remove(&canvas_id);
                Ok(Vec::new())
            }
        }
    }

    fn apply_canvas(&mut self, command: CanvasCommand) -> Result<Vec<EngineEvent>, ContractError> {
        let canvas_id = canvas_id_for_command(&command);
        let canvas = self
            .canvases
            .entry(canvas_id)
            .or_insert_with(|| Box::new(CanvasState::new(canvas_id)));
        canvas.apply(command)?;
        Ok(vec![EngineEvent::CanvasPublished(canvas.snapshot())])
    }

    fn apply_geometry(
        &mut self,
        command: GeometryCommand,
    ) -> Result<Vec<EngineEvent>, ContractError> {
        let stream_id = stream_id_for_geometry_command(&command);
        let geometry = self
            .geometry
            .entry(stream_id)
            .or_insert_with(|| GeometryEngine::new(stream_id));
        geometry.apply(command)?;

        let rules = geometry.rules().clone();
        let mut events = Vec::new();
        for canvas in self.canvases.values_mut() {
            if canvas.publish_rules(rules.clone()).is_some() {
                events.push(EngineEvent::CanvasPublished(canvas.snapshot()));
            }
        }

        Ok(events)
    }
}

fn canvas_id_for_command(command: &CanvasCommand) -> CanvasId {
    match command {
        CanvasCommand::BindStream { canvas_id, .. }
        | CanvasCommand::SetTool { canvas_id, .. }
        | CanvasCommand::SetViewport { canvas_id, .. }
        | CanvasCommand::SetSelection { canvas_id, .. }
        | CanvasCommand::SetClassVisibility { canvas_id, .. } => *canvas_id,
    }
}

fn stream_id_for_geometry_command(command: &GeometryCommand) -> StreamId {
    match command {
        GeometryCommand::SetRuleSet(rules) => rules.stream_id,
        GeometryCommand::UpsertRule { stream_id, .. }
        | GeometryCommand::DeleteRule { stream_id, .. }
        | GeometryCommand::MoveVertex { stream_id, .. }
        | GeometryCommand::CommitDraft { stream_id } => *stream_id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use robo_contracts::{
        CanvasCommand, CommandOrigin, FrameId, FrameRef, FrameTransport, ImageSize, PixelFormat,
        RoboCommand, SessionCommand, StreamCommand, StreamDescriptor,
    };

    #[test]
    fn stream_frame_reaches_bound_canvas_as_snapshot() {
        let mut session = RoboSession::new("test");
        let canvas_id = CanvasId::new();
        let stream_id = StreamId::new();

        session.dispatch(CommandEnvelope::new(
            CommandOrigin::Ui {
                actor: "test".into(),
            },
            RoboCommand::Session(SessionCommand::CreateCanvas(canvas_id)),
        ));
        session.dispatch(CommandEnvelope::new(
            CommandOrigin::Ui {
                actor: "test".into(),
            },
            RoboCommand::Canvas(CanvasCommand::BindStream {
                canvas_id,
                stream_id,
            }),
        ));
        session.dispatch(CommandEnvelope::new(
            CommandOrigin::Engine {
                name: "stream".into(),
            },
            RoboCommand::Stream(StreamCommand::Register(StreamDescriptor {
                id: stream_id,
                label: "Camera A".into(),
                uri: "simulated".into(),
                target_preview_fps: 3.0,
            })),
        ));

        let update = session.dispatch(CommandEnvelope::new(
            CommandOrigin::Engine {
                name: "stream".into(),
            },
            RoboCommand::Stream(StreamCommand::PublishFrame(FrameRef {
                stream_id,
                frame_id: FrameId(1),
                timestamp_ns: 100,
                size: ImageSize {
                    width: 640,
                    height: 480,
                },
                pixel_format: PixelFormat::Rgba8,
                transport: FrameTransport::CpuBuffer {
                    buffer_id: "frame-1".into(),
                },
            })),
        ));

        assert!(update.events.iter().any(|event| {
            matches!(
                event,
                EngineEvent::CanvasPublished(snapshot)
                    if snapshot.canvas_id == canvas_id
                        && snapshot.frame.as_ref().is_some_and(|frame| frame.frame_id == FrameId(1))
            )
        }));
    }
}
