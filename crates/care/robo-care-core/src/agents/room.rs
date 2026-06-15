use crate::traits::room::{RoomAgent, RoomCounters};
use crate::types::RoomState;

#[derive(Debug)]
pub struct HysteresisRoomAgent {
    state: RoomState,
    occupied_frames: u64,
    empty_frames: u64,
    occupied_confirm_frames: u64,
    empty_confirm_frames: u64,
}

impl HysteresisRoomAgent {
    pub fn new(occupied_confirm_frames: u64, empty_confirm_frames: u64) -> Self {
        Self {
            state: RoomState::Unknown,
            occupied_frames: 0,
            empty_frames: 0,
            occupied_confirm_frames,
            empty_confirm_frames,
        }
    }
}

impl RoomAgent for HysteresisRoomAgent {
    fn observe(&mut self, person_count: u32) {
        if person_count > 0 {
            self.occupied_frames += 1;
            self.empty_frames = 0;
        } else {
            self.empty_frames += 1;
            self.occupied_frames = 0;
        }

        self.state = if person_count > 1 {
            RoomState::MultiPersonActivity
        } else if self.occupied_frames >= self.occupied_confirm_frames {
            RoomState::Occupied
        } else if self.empty_frames >= self.empty_confirm_frames {
            RoomState::Empty
        } else if person_count > 0 {
            RoomState::OccupiedCandidate
        } else {
            RoomState::EmptyCandidate
        };
    }

    fn state(&self) -> RoomState {
        self.state
    }

    fn counters(&self) -> RoomCounters {
        RoomCounters {
            occupied_frames: self.occupied_frames,
            empty_frames: self.empty_frames,
        }
    }

    fn reset(&mut self) {
        self.state = RoomState::Unknown;
        self.occupied_frames = 0;
        self.empty_frames = 0;
    }
}
