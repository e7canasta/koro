use crate::types::{AlertLatch, ClinicalEvent};

pub trait LatchManager: Send + Sync + std::fmt::Debug {
    fn observe(&mut self, condition_present: bool, now: f64);
    fn state(&self) -> AlertLatch;
    fn take_event(&mut self) -> Option<ClinicalEvent>;
    fn last_sent_at(&self) -> Option<f64>;
    fn acknowledge(&mut self, now: f64);
    fn reconfigure(&mut self, confirm_frames: u64, cooldown_secs: f64);
}
