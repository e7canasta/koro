use crate::types::RoomState;

pub struct RoomCounters {
    pub occupied_frames: u64,
    pub empty_frames: u64,
}

pub trait RoomAgent: Send + Sync + std::fmt::Debug {
    fn observe(&mut self, person_count: u32);
    fn state(&self) -> RoomState;
    fn counters(&self) -> RoomCounters;
    fn reset(&mut self);
}
