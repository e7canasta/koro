use crate::types::{ClinicalFact, RoleAssignment};

pub trait RoleAssigner: Send + Sync + std::fmt::Debug {
    fn observe(&mut self, facts: &[ClinicalFact], room_was_empty: bool);
    fn assignment(&self) -> &RoleAssignment;
    fn resident_track_id(&self) -> Option<u32>;
    fn lost_frame_count(&self) -> u64;
    fn reset(&mut self);
}
