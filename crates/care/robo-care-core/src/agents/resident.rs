use std::collections::HashMap;

use crate::traits::resident::ResidentAgent;
use crate::types::{
    HysteresisPosition, ImagePoint, PostureClass, ResidentObservation, ResidentState,
    ValidatedContext,
};

#[derive(Debug, Clone, Copy, PartialEq)]
enum ZonePosition {
    Inner,
    Deadband,
    Outer,
}

#[derive(Debug)]
pub struct HysteresisResidentAgent {
    state: ResidentState,
    hysteresis_position: HysteresisPosition,
    confirmation_counters: HashMap<String, u64>,
    candidate_state_id: i64,
    candidate_frames: u64,
    state_entered_at: f64,
    in_bed_confirm_frames: u64,
    out_of_bed_confirm_frames: u64,
    floor_confirm_frames: u64,
}

impl HysteresisResidentAgent {
    pub fn new() -> Self {
        Self {
            state: ResidentState::Unknown,
            hysteresis_position: HysteresisPosition::Inner,
            confirmation_counters: HashMap::new(),
            candidate_state_id: -1,
            candidate_frames: 0,
            state_entered_at: 0.0,
            in_bed_confirm_frames: 6,
            out_of_bed_confirm_frames: 6,
            floor_confirm_frames: 30,
        }
    }

    pub fn with_thresholds(in_bed: u64, out_of_bed: u64, floor: u64) -> Self {
        Self {
            in_bed_confirm_frames: in_bed,
            out_of_bed_confirm_frames: out_of_bed,
            floor_confirm_frames: floor,
            ..Self::new()
        }
    }
}

impl Default for HysteresisResidentAgent {
    fn default() -> Self {
        Self::new()
    }
}

impl ResidentAgent for HysteresisResidentAgent {
    fn observe(&mut self, obs: &ResidentObservation, context: &ValidatedContext) {
        if !obs.visible {
            self.state = ResidentState::NoPersonVisible;
            return;
        }

        let bed_zones = match &context.bed_zones {
            Some(z) => z,
            None => {
                self.state = ResidentState::StandingCandidate;
                self.hysteresis_position = HysteresisPosition::Outer;
                return;
            }
        };

        let zone_pos = compute_zone_position(self.state, obs.anchor, bed_zones);
        let raw = derive_raw_state(zone_pos, obs.posture);

        let confirmed = self.apply_frame_confirmation(raw, self.state);

        self.state = confirmed;
        self.hysteresis_position = match zone_pos {
            ZonePosition::Inner => HysteresisPosition::Inner,
            ZonePosition::Deadband => HysteresisPosition::Deadband,
            ZonePosition::Outer => HysteresisPosition::Outer,
        };

        let mut c = HashMap::new();
        c.insert("candidate_target".into(), self.candidate_state_id as u64);
        c.insert("candidate_frames".into(), self.candidate_frames);
        self.confirmation_counters = c;
    }

    fn state(&self) -> ResidentState {
        self.state
    }

    fn hysteresis_position(&self) -> HysteresisPosition {
        self.hysteresis_position
    }

    fn confirmation_counters(&self) -> HashMap<String, u64> {
        self.confirmation_counters.clone()
    }

    fn time_in_current_state(&self, now: f64) -> f64 {
        (now - self.state_entered_at).max(0.0)
    }

    fn reset(&mut self) {
        self.state = ResidentState::Unknown;
        self.hysteresis_position = HysteresisPosition::Inner;
        self.confirmation_counters.clear();
        self.candidate_state_id = -1;
        self.candidate_frames = 0;
        self.state_entered_at = 0.0;
    }
}

impl HysteresisResidentAgent {
    fn apply_frame_confirmation(
        &mut self,
        target: ResidentState,
        previous: ResidentState,
    ) -> ResidentState {
        if target == ResidentState::Unknown {
            return previous;
        }

        if target == ResidentState::DeadbandBedEdge {
            return target;
        }

        let Some(confirmed) = target.confirmed_from_candidate() else {
            return target;
        };

        if previous == confirmed {
            return previous;
        }

        let target_idx = resident_state_index(target);

        if previous.is_candidate() {
            let prev_confirmed = previous.confirmed_from_candidate();
            if prev_confirmed != Some(confirmed) {
                self.candidate_state_id = target_idx;
                self.candidate_frames = 1;
                return target;
            }
        }

        let prev_target = self.candidate_state_id;
        if prev_target != target_idx {
            self.candidate_state_id = target_idx;
            self.candidate_frames = 1;
            return target;
        }

        self.candidate_frames += 1;

        let threshold: u64 = match confirmed {
            ResidentState::InBed => self.in_bed_confirm_frames,
            ResidentState::SittingEdge => self.in_bed_confirm_frames,
            ResidentState::Standing => self.in_bed_confirm_frames,
            ResidentState::OutOfBed => self.out_of_bed_confirm_frames,
            ResidentState::ProlongedFloorOccupancy => self.floor_confirm_frames,
            _ => self.in_bed_confirm_frames,
        };

        if self.candidate_frames >= threshold {
            return confirmed;
        }

        target
    }
}

fn prev_zone_position(prev_state: ResidentState) -> Option<ZonePosition> {
    match prev_state {
        ResidentState::InBed | ResidentState::InBedCandidate => Some(ZonePosition::Inner),
        ResidentState::DeadbandBedEdge => Some(ZonePosition::Deadband),
        ResidentState::SittingEdge
        | ResidentState::SittingEdgeCandidate
        | ResidentState::Standing
        | ResidentState::StandingCandidate
        | ResidentState::OutOfBed
        | ResidentState::OutOfBedCandidate
        | ResidentState::PersonDownCandidate
        | ResidentState::ProlongedFloorOccupancy => Some(ZonePosition::Outer),
        _ => None, // Unknown, NoPersonVisible — no previous zone
    }
}

fn point_in_polygon(px: f32, py: f32, polygon: &[ImagePoint]) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut inside = false;
    let n = polygon.len();
    let mut j = n - 1;
    for i in 0..n {
        let xi = polygon[i].x;
        let yi = polygon[i].y;
        let xj = polygon[j].x;
        let yj = polygon[j].y;
        if (yi > py) != (yj > py) && px < (xj - xi) * (py - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn compute_zone_position(
    prev_state: ResidentState,
    anchor: ImagePoint,
    zones: &crate::types::BedZones,
) -> ZonePosition {
    let inner = &zones.inner;
    let outer = &zones.outer;

    if point_in_polygon(anchor.x, anchor.y, inner) {
        return ZonePosition::Inner;
    }

    if !point_in_polygon(anchor.x, anchor.y, outer) {
        return ZonePosition::Outer;
    }

    // Between inner and outer = deadband
    match prev_zone_position(prev_state) {
        Some(ZonePosition::Inner) | Some(ZonePosition::Outer) => ZonePosition::Deadband,
        Some(ZonePosition::Deadband) => ZonePosition::Deadband,
        None => ZonePosition::Deadband,
    }
}

fn derive_raw_state(zone_pos: ZonePosition, posture: PostureClass) -> ResidentState {
    match zone_pos {
        ZonePosition::Deadband => ResidentState::DeadbandBedEdge,
        ZonePosition::Inner => match posture {
            PostureClass::Horizontal => ResidentState::InBedCandidate,
            PostureClass::Sitting => ResidentState::SittingEdgeCandidate,
            _ => ResidentState::StandingCandidate,
        },
        ZonePosition::Outer => match posture {
            PostureClass::Horizontal => ResidentState::PersonDownCandidate,
            PostureClass::Sitting => ResidentState::SittingEdgeCandidate,
            PostureClass::Standing => ResidentState::StandingCandidate,
            _ => ResidentState::StandingCandidate,
        },
    }
}

fn resident_state_index(state: ResidentState) -> i64 {
    match state {
        ResidentState::Unknown => 0,
        ResidentState::NoPersonVisible => 1,
        ResidentState::InBed => 2,
        ResidentState::InBedCandidate => 3,
        ResidentState::DeadbandBedEdge => 4,
        ResidentState::SittingEdgeCandidate => 5,
        ResidentState::SittingEdge => 6,
        ResidentState::StandingCandidate => 7,
        ResidentState::Standing => 8,
        ResidentState::OutOfBedCandidate => 9,
        ResidentState::OutOfBed => 10,
        ResidentState::PersonDownCandidate => 11,
        ResidentState::ProlongedFloorOccupancy => 12,
    }
}
