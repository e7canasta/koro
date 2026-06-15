use serde::{Deserialize, Serialize};

// ─── Occupancy ──────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomState {
    Unknown,
    OccupiedCandidate,
    Occupied,
    EmptyCandidate,
    Empty,
    MultiPersonActivity,
}

// ─── Resident posture + position ────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
pub enum ResidentState {
    Unknown,
    NoPersonVisible,
    InBed,
    InBedCandidate,
    DeadbandBedEdge,
    SittingEdgeCandidate,
    SittingEdge,
    StandingCandidate,
    Standing,
    OutOfBedCandidate,
    OutOfBed,
    PersonDownCandidate,
    ProlongedFloorOccupancy,
}

impl ResidentState {
    pub fn is_candidate(&self) -> bool {
        use ResidentState::*;
        matches!(
            self,
            InBedCandidate
                | SittingEdgeCandidate
                | StandingCandidate
                | OutOfBedCandidate
                | PersonDownCandidate
        )
    }

    pub fn confirmed_from_candidate(&self) -> Option<ResidentState> {
        use ResidentState::*;
        Some(match self {
            InBedCandidate => InBed,
            SittingEdgeCandidate => SittingEdge,
            StandingCandidate => Standing,
            OutOfBedCandidate => OutOfBed,
            PersonDownCandidate => ProlongedFloorOccupancy,
            _ => return None,
        })
    }
}

// ─── Alert latch lifecycle ──────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlertLatch {
    Inactive,
    Candidate,
    Confirmed,
    Sent,
    Cooldown,
    Resolved,
}

// ─── Hysteresis ─────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HysteresisPosition {
    Inner,
    Deadband,
    Outer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HysteresisState {
    Stable,
    Deadband,
    Candidate,
}

// ─── Posture ────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
pub enum PostureClass {
    Standing,
    Sitting,
    Horizontal,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostureResult {
    pub posture: PostureClass,
    pub confidence: f32,
    pub torso_angle_deg: f32,
    pub body_axis_ratio: f32,
}

// ─── Sensory input ──────────────────────────────────────────

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ImagePoint {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ImageRect {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Detection {
    pub track_id: Option<u32>,
    pub class_name: String,
    pub confidence: f32,
    pub bbox: ImageRect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoseObservation {
    pub track_id: Option<u32>,
    pub has_person_pose: bool,
    pub keypoints: Vec<(f32, f32, f32)>, // (x, y, confidence)
    pub keypoint_names: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrameObservations {
    pub camera_id: String,
    pub timestamp: f64,
    pub frame_id: u64,
    pub persons: Vec<Detection>,
    pub poses: Vec<PoseObservation>,
    pub person_count: u32,
}

// ─── Spatial context ────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextSignal {
    pub entity: String,
    pub state: String,
    pub source: String,
    pub confidence: f32,
    pub stale: bool,
    pub updated_at: f64,
    pub geometry: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BedZones {
    pub inner: Vec<ImagePoint>,
    pub nominal: Vec<ImagePoint>,
    pub outer: Vec<ImagePoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidatedContext {
    pub bed: Option<ContextSignal>,
    pub bed_zones: Option<BedZones>,
    pub mobility_aids: Vec<ContextSignal>,
}

// ─── Outputs ────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreOutputs {
    pub events: Vec<ClinicalEvent>,
    pub refresh_requests: Vec<RefreshRequest>,
    pub telemetry: TelemetrySnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClinicalEvent {
    pub event_id: String,
    pub camera_id: String,
    pub event_type: ClinicalEventType,
    pub risk_level: f32,
    pub created_at: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClinicalEventType {
    BedExit,
    ProlongedFloorOccupancy,
    MobilityAidOutOfReach,
    SittingEdgeAlert,
    ResidentLeftRoom,
    ContextStale,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefreshRequest {
    pub request_type: RefreshType,
    pub reason: String,
    pub camera_id: String,
    pub created_at: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RefreshType {
    RefreshBedZone,
    RefreshMobilityAids,
    RefreshRoomGeometry,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetrySnapshot {
    pub camera_id: String,
    pub timestamp: f64,
    pub frame_id: u64,
    pub room_state: RoomState,
    pub resident_state: ResidentState,
    pub bed_exit_latch: AlertLatch,
    pub fall_latch: AlertLatch,
    pub person_count: u32,
    pub bed_context_valid: bool,
    pub mobility_aid_count: u32,
}

// ─── Clinical facts ─────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClinicalFact {
    pub track_id: u32,
    pub time_in_room: f64,
    pub is_horizontal: bool,
    pub anchor_in_bed: bool,
    pub just_entered: bool,
    pub is_absent: bool,
}

// ─── Configuration ──────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomConfig {
    pub camera_id: String,
    pub occupied_confirm_frames: u64,
    pub empty_confirm_frames: u64,
    pub fall_candidate_frames: u64,
    pub floor_confirm_frames: u64,
    pub fall_alert_frames: u64,
    pub resident_lost_timeout_frames: u64,
    pub cooldown_duration_secs: f64,
    pub in_bed_confirm_frames: u64,
    pub out_of_bed_confirm_frames: u64,
    pub risk_level: RiskLevel,
    pub mobility_aid_user: bool,
    pub wheelchair_user: bool,
}

impl Default for RoomConfig {
    fn default() -> Self {
        Self {
            camera_id: String::new(),
            occupied_confirm_frames: 6,
            empty_confirm_frames: 36,
            fall_candidate_frames: 6,
            floor_confirm_frames: 30,
            fall_alert_frames: 60,
            resident_lost_timeout_frames: 60,
            cooldown_duration_secs: 60.0,
            in_bed_confirm_frames: 6,
            out_of_bed_confirm_frames: 6,
            risk_level: RiskLevel::Auto,
            mobility_aid_user: false,
            wheelchair_user: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Auto,
}

// ─── Risk ───────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct RiskInput {
    pub transition_from: ResidentState,
    pub transition_to: ResidentState,
    pub hour_of_day: f32,
    pub inactivity_secs: f64,
    pub mobility_aid_user: bool,
    pub aid_in_reach: bool,
    pub wheelchair_user: bool,
    pub days_since_last_fall: Option<u32>,
    pub sleep_regularity_index: f32,
}

// ─── Role ───────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoleState {
    Unassigned,
    Assigned,
    Lost,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleAssignment {
    pub state: RoleState,
    pub resident_track_id: Option<u32>,
    pub lost_frame_count: u64,
    pub assigned_at: Option<f64>,
}

impl Default for RoleAssignment {
    fn default() -> Self {
        Self {
            state: RoleState::Unassigned,
            resident_track_id: None,
            lost_frame_count: 0,
            assigned_at: None,
        }
    }
}

// ─── Context health ─────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BedState {
    Unknown,
    Valid,
    Stale,
    ManualFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MobilityAidState {
    Unknown,
    NotVisible,
    NearResident,
    NearBed,
    OutOfReach,
    NeedsRefresh,
    Stale,
    Located,
}

#[derive(Debug, Clone)]
pub struct ContextHealth {
    pub bed_state: BedState,
    pub refresh_requests: Vec<RefreshRequest>,
    pub warnings: Vec<String>,
}

// ─── Resident observation (for ResidentAgent) ───────────────

#[derive(Debug, Clone)]
pub struct ResidentObservation {
    pub track_id: u32,
    pub anchor: ImagePoint,
    pub posture: PostureClass,
    pub bbox: ImageRect,
    pub visible: bool,
}
