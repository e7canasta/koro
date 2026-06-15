use std::time::{Duration, Instant};

use robo_contracts::{
    CanvasCommand, CanvasId, CanvasLayer, CanvasSnapshot, CommandEnvelope, CommandOrigin,
    Detection2D, DetectionSet, FrameId, FrameRef, FrameTransport, GeometryCommand,
    GeometryEvaluation, GeometryRule, ImageSize, InferenceCommand, ModelId, PixelFormat,
    RoboCommand, SessionCommand, StreamCommand, StreamDescriptor, StreamId,
};

use crate::RoboSession;

pub struct SessionBridge {
    session: RoboSession,
    canvas_id: CanvasId,
    stream_id: Option<StreamId>,
    model_id: ModelId,
    source_label: String,
    started_at: Instant,
    frame_count: u64,
    geometry_evaluations: Vec<GeometryEvaluation>,
}

impl SessionBridge {
    pub fn new() -> Self {
        let session = RoboSession::new("robo-app-v2");
        let canvas_id = CanvasId::new();
        let mut bridge = Self {
            session,
            canvas_id,
            stream_id: None,
            model_id: ModelId::new(),
            source_label: String::new(),
            started_at: Instant::now(),
            frame_count: 0,
            geometry_evaluations: Vec::new(),
        };

        bridge.dispatch(RoboCommand::Session(SessionCommand::CreateCanvas(
            canvas_id,
        )));

        bridge
    }

    #[allow(dead_code)]
    pub fn snapshot(&self) -> Option<CanvasSnapshot> {
        self.session.canvas(self.canvas_id).map(|c| c.snapshot())
    }

    #[allow(dead_code)]
    pub fn revision(&self) -> u64 {
        self.session
            .canvas(self.canvas_id)
            .map(|c| c.revision().0)
            .unwrap_or(0)
    }

    #[allow(dead_code)]
    pub fn layers(&self) -> Vec<CanvasLayer> {
        self.session
            .canvas(self.canvas_id)
            .map(|c| c.snapshot().layers)
            .unwrap_or_default()
    }

    #[allow(dead_code)]
    pub fn geometry_evaluations(&self) -> &[GeometryEvaluation] {
        &self.geometry_evaluations
    }

    pub fn set_class_visibility(&mut self, class_label: &str, visible: bool) {
        self.dispatch(RoboCommand::Canvas(CanvasCommand::SetClassVisibility {
            canvas_id: self.canvas_id,
            class_label: class_label.to_string(),
            visible,
        }));
    }

    /// Append geometry evaluations produced by pipeline stages.
    pub fn append_geometry_evaluations(&mut self, evals: Vec<GeometryEvaluation>) {
        self.geometry_evaluations.extend(evals);
    }

    pub fn bind_stream(
        &mut self,
        source_id: &str,
        label: &str,
        uri: &str,
        geometry_rules: Vec<GeometryRule>,
    ) {
        let stream_id = stream_id_from_source(source_id);
        self.stream_id = Some(stream_id);
        self.source_label = label.to_string();

        self.dispatch(RoboCommand::Stream(StreamCommand::Register(
            StreamDescriptor {
                id: stream_id,
                label: label.to_string(),
                uri: uri.to_string(),
                target_preview_fps: 6.0,
            },
        )));

        self.dispatch(RoboCommand::Canvas(CanvasCommand::BindStream {
            canvas_id: self.canvas_id,
            stream_id,
        }));

        for rule in geometry_rules {
            self.dispatch(RoboCommand::Geometry(GeometryCommand::UpsertRule {
                stream_id,
                rule,
            }));
        }
    }

    pub fn publish_frame(
        &mut self,
        width: u32,
        height: u32,
        source_frame_id: u64,
        external_detections: Option<Vec<Detection2D>>,
    ) -> usize {
        let Some(stream_id) = self.stream_id else {
            return 0;
        };

        self.frame_count += 1;
        let frame_id = FrameId(source_frame_id);
        let timestamp_ns = self.started_at.elapsed().as_nanos() as u64;

        let frame_ref = FrameRef {
            stream_id,
            frame_id,
            timestamp_ns,
            size: ImageSize { width, height },
            pixel_format: PixelFormat::Rgba8,
            transport: FrameTransport::CpuBuffer {
                buffer_id: format!("frame-{}", source_frame_id),
            },
        };

        self.dispatch(RoboCommand::Stream(StreamCommand::PublishFrame(frame_ref)));

        let detections = match external_detections {
            Some(dets) => dets,
            None => return 0,
        };
        let detection_count = detections.len();

        self.dispatch(RoboCommand::Inference(InferenceCommand::PublishDetections(
            DetectionSet {
                stream_id,
                frame_id,
                model_id: self.model_id,
                detections,
            },
        )));

        detection_count
    }

    fn dispatch(&mut self, command: RoboCommand) {
        let envelope = CommandEnvelope::new(
            CommandOrigin::Ui {
                actor: "robo-app-v2".into(),
            },
            command,
        );
        let update = self.session.dispatch(envelope);
        for event in &update.events {
            if let robo_contracts::EngineEvent::GeometryEvaluated(eval) = event {
                self.geometry_evaluations.push(eval.clone());
            }
        }
    }
}

fn stream_id_from_source(source_id: &str) -> StreamId {
    let uuid_val = uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, source_id.as_bytes());
    StreamId::from_uuid(uuid_val)
}

impl std::fmt::Debug for SessionBridge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionBridge")
            .field("source_label", &self.source_label)
            .field("frame_count", &self.frame_count)
            .field(
                "elapsed",
                &Duration::from_secs(self.started_at.elapsed().as_secs()),
            )
            .finish()
    }
}
