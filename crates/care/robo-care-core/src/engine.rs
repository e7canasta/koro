use crate::agents::context::FreshnessContextGuardian;
use crate::agents::facts::DefaultFactComputer;
use crate::agents::latch::CountingLatchManager;
use crate::agents::posture::TorsoAngleClassifier;
use crate::agents::resident::HysteresisResidentAgent;
use crate::agents::risk::AnatomyOfFallsRiskEvaluator;
use crate::agents::role::PriorityRoleAssigner;
use crate::agents::room::HysteresisRoomAgent;
use crate::traits::context::ContextGuardian;
use crate::traits::facts::ClinicalFactComputer;
use crate::traits::latch::LatchManager;
use crate::traits::posture::PostureClassifier;
use crate::traits::resident::ResidentAgent;
use crate::traits::risk::RiskEvaluator;
use crate::traits::role::RoleAssigner;
use crate::traits::room::RoomAgent;
use crate::types::{
    ClinicalEvent, ClinicalEventType, CoreOutputs, FrameObservations, ResidentObservation,
    ResidentState, RiskInput, RoomConfig, RoomState, TelemetrySnapshot, ValidatedContext,
};

pub struct CoreEngine {
    camera_id: String,
    config: RoomConfig,
    pub context: ValidatedContext,

    room: Box<dyn RoomAgent>,
    resident: Box<dyn ResidentAgent>,
    role_assigner: Box<dyn RoleAssigner>,
    risk_evaluator: Box<dyn RiskEvaluator>,
    posture_classifier: Box<dyn PostureClassifier>,
    fact_computer: Box<dyn ClinicalFactComputer>,
    context_guardian: Box<dyn ContextGuardian>,

    bed_exit_latch: Box<dyn LatchManager>,
    fall_latch: Box<dyn LatchManager>,
    mobility_latch: Box<dyn LatchManager>,

    prev_resident_state: ResidentState,
    telemetry_person_count: u32,
}

impl CoreEngine {
    pub fn new(camera_id: String, config: RoomConfig) -> Self {
        Self {
            camera_id: camera_id.clone(),
            config: config.clone(),
            context: ValidatedContext {
                bed: None,
                bed_zones: None,
                mobility_aids: Vec::new(),
            },
            room: Box::new(HysteresisRoomAgent::new(
                config.occupied_confirm_frames,
                config.empty_confirm_frames,
            )),
            resident: Box::new(HysteresisResidentAgent::with_thresholds(
                config.in_bed_confirm_frames,
                config.out_of_bed_confirm_frames,
                config.floor_confirm_frames,
            )),
            role_assigner: Box::new(PriorityRoleAssigner::new(
                6,
                config.resident_lost_timeout_frames,
            )),
            risk_evaluator: Box::new(AnatomyOfFallsRiskEvaluator::new()),
            posture_classifier: Box::new(TorsoAngleClassifier::new()),
            fact_computer: Box::new(DefaultFactComputer::new()),
            context_guardian: Box::new(FreshnessContextGuardian::new()),
            bed_exit_latch: Box::new(CountingLatchManager::new(
                6,
                config.cooldown_duration_secs,
                format!("{}-bed_exit", camera_id),
            )),
            fall_latch: Box::new(CountingLatchManager::new(
                config.floor_confirm_frames,
                config.cooldown_duration_secs * 2.0,
                format!("{}-fall", camera_id),
            )),
            mobility_latch: Box::new(CountingLatchManager::new(
                12,
                config.cooldown_duration_secs * 5.0,
                format!("{}-mobility", camera_id),
            )),
            prev_resident_state: ResidentState::Unknown,
            telemetry_person_count: 0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn with_agents(
        camera_id: String,
        config: RoomConfig,
        room: Box<dyn RoomAgent>,
        resident: Box<dyn ResidentAgent>,
        role_assigner: Box<dyn RoleAssigner>,
        risk_evaluator: Box<dyn RiskEvaluator>,
        posture_classifier: Box<dyn PostureClassifier>,
        fact_computer: Box<dyn ClinicalFactComputer>,
        context_guardian: Box<dyn ContextGuardian>,
        bed_exit_latch: Box<dyn LatchManager>,
        fall_latch: Box<dyn LatchManager>,
        mobility_latch: Box<dyn LatchManager>,
    ) -> Self {
        Self {
            camera_id,
            config,
            context: ValidatedContext {
                bed: None,
                bed_zones: None,
                mobility_aids: Vec::new(),
            },
            room,
            resident,
            role_assigner,
            risk_evaluator,
            posture_classifier,
            fact_computer,
            context_guardian,
            bed_exit_latch,
            fall_latch,
            mobility_latch,
            prev_resident_state: ResidentState::Unknown,
            telemetry_person_count: 0,
        }
    }

    /// PLC scan cycle: perceive → think → act.
    /// Called once per frame.
    pub fn tick(&mut self, observations: &FrameObservations, now: f64) -> CoreOutputs {
        // ── PERCEIVE ──────────────────────────────

        self.room.observe(observations.person_count);

        let facts = self.fact_computer.compute(observations, &self.context, now);

        let room_was_empty = matches!(self.room.state(), RoomState::Empty | RoomState::Unknown);
        self.role_assigner.observe(&facts, room_was_empty);

        // ── THINK ─────────────────────────────────

        if let Some(track_id) = self.role_assigner.resident_track_id() {
            if let Some(obs) = self.build_resident_observation(observations, track_id) {
                self.resident.observe(&obs, &self.context);
            }
        }

        self.prev_resident_state = self.resident.state();

        let resident_state = self.resident.state();
        let room_state = self.room.state();

        let bed_exit_condition = matches!(
            resident_state,
            ResidentState::SittingEdge
                | ResidentState::Standing
                | ResidentState::OutOfBed
                | ResidentState::OutOfBedCandidate
        );

        let fall_condition = matches!(
            resident_state,
            ResidentState::PersonDownCandidate | ResidentState::ProlongedFloorOccupancy
        );

        let mobility_condition = false; // Placeholder: needs mobility aid distance logic

        self.bed_exit_latch.observe(bed_exit_condition, now);
        self.fall_latch.observe(fall_condition, now);
        self.mobility_latch.observe(mobility_condition, now);

        let ctx_health = self.context_guardian.evaluate(&self.context, now);

        // ── ACT ───────────────────────────────────

        let mut events = Vec::new();

        if let Some(event) = self.bed_exit_latch.take_event() {
            let risk = self.risk_evaluator.evaluate(&RiskInput {
                transition_from: ResidentState::InBed,
                transition_to: resident_state,
                hour_of_day: (now % 86400.0 / 3600.0) as f32,
                inactivity_secs: self.resident.time_in_current_state(now),
                mobility_aid_user: self.config.mobility_aid_user,
                aid_in_reach: false,
                wheelchair_user: self.config.wheelchair_user,
                days_since_last_fall: None,
                sleep_regularity_index: 50.0,
            });
            events.push(ClinicalEvent {
                risk_level: risk,
                event_type: ClinicalEventType::BedExit,
                camera_id: self.camera_id.clone(),
                created_at: now,
                ..event
            });
        }

        if let Some(event) = self.fall_latch.take_event() {
            let risk = self.risk_evaluator.evaluate(&RiskInput {
                transition_from: ResidentState::InBed,
                transition_to: resident_state,
                hour_of_day: (now % 86400.0 / 3600.0) as f32,
                inactivity_secs: self.resident.time_in_current_state(now),
                mobility_aid_user: self.config.mobility_aid_user,
                aid_in_reach: false,
                wheelchair_user: self.config.wheelchair_user,
                days_since_last_fall: None,
                sleep_regularity_index: 50.0,
            });
            events.push(ClinicalEvent {
                risk_level: risk,
                event_type: ClinicalEventType::ProlongedFloorOccupancy,
                camera_id: self.camera_id.clone(),
                created_at: now,
                ..event
            });
        }

        if let Some(event) = self.mobility_latch.take_event() {
            events.push(event);
        }

        self.telemetry_person_count = observations.person_count;

        CoreOutputs {
            events,
            refresh_requests: ctx_health.refresh_requests,
            telemetry: TelemetrySnapshot {
                camera_id: self.camera_id.clone(),
                timestamp: observations.timestamp,
                frame_id: observations.frame_id,
                room_state,
                resident_state,
                bed_exit_latch: self.bed_exit_latch.state(),
                fall_latch: self.fall_latch.state(),
                person_count: self.telemetry_person_count,
                bed_context_valid: matches!(ctx_health.bed_state, crate::types::BedState::Valid),
                mobility_aid_count: self.context.mobility_aids.len() as u32,
            },
        }
    }

    fn build_resident_observation(
        &self,
        observations: &FrameObservations,
        track_id: u32,
    ) -> Option<ResidentObservation> {
        let person = observations
            .persons
            .iter()
            .find(|p| p.track_id == Some(track_id))?;

        let pose = observations
            .poses
            .iter()
            .find(|p| p.track_id == Some(track_id));

        let posture = pose
            .map(|p| self.posture_classifier.classify(&p.keypoints))
            .unwrap_or(crate::types::PostureClass::Unknown);

        let anchor = if let Some(p) = pose {
            compute_anchor_from_keypoints(&p.keypoints)
        } else {
            Some(crate::types::ImagePoint {
                x: (person.bbox.x1 + person.bbox.x2) / 2.0,
                y: (person.bbox.y1 + person.bbox.y2) * 0.9,
            })
        }?;

        Some(ResidentObservation {
            track_id,
            anchor,
            posture,
            bbox: person.bbox,
            visible: true,
        })
    }

    pub fn room_state(&self) -> RoomState {
        self.room.state()
    }

    pub fn resident_state(&self) -> ResidentState {
        self.resident.state()
    }

    pub fn resident_track_id(&self) -> Option<u32> {
        self.role_assigner.resident_track_id()
    }
}

impl std::fmt::Debug for CoreEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CoreEngine")
            .field("camera_id", &self.camera_id)
            .field("room_state", &self.room.state())
            .field("resident_state", &self.resident.state())
            .finish()
    }
}

fn compute_anchor_from_keypoints(
    keypoints: &[(f32, f32, f32)],
) -> Option<crate::types::ImagePoint> {
    // Left hip (index 11) and right hip (index 12) in COCO format
    let lh = keypoints.get(11).filter(|k| k.2 > 0.5);
    let rh = keypoints.get(12).filter(|k| k.2 > 0.5);

    match (lh, rh) {
        (Some(l), Some(r)) => Some(crate::types::ImagePoint {
            x: (l.0 + r.0) / 2.0,
            y: (l.1 + r.1) / 2.0,
        }),
        (Some(k), None) | (None, Some(k)) => Some(crate::types::ImagePoint { x: k.0, y: k.1 }),
        (None, None) => None,
    }
}
