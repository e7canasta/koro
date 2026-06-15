use crate::traits::latch::LatchManager;
use crate::types::{AlertLatch, ClinicalEvent, ClinicalEventType};

#[derive(Debug)]
pub struct CountingLatchManager {
    phase: AlertLatch,
    confirm_frames: u64,
    cooldown_secs: f64,
    confirm_count: u64,
    cooldown_start: Option<f64>,
    last_sent_at: Option<f64>,
    pending_event: Option<ClinicalEvent>,
    event_id_prefix: String,
}

impl CountingLatchManager {
    pub fn new(confirm_frames: u64, cooldown_secs: f64, event_id_prefix: String) -> Self {
        Self {
            phase: AlertLatch::Inactive,
            confirm_frames,
            cooldown_secs,
            confirm_count: 0,
            cooldown_start: None,
            last_sent_at: None,
            pending_event: None,
            event_id_prefix,
        }
    }
}

impl LatchManager for CountingLatchManager {
    fn observe(&mut self, condition_present: bool, now: f64) {
        match self.phase {
            AlertLatch::Inactive => {
                if condition_present {
                    self.confirm_count += 1;
                } else {
                    self.confirm_count = self.confirm_count.saturating_sub(1);
                }
                if self.confirm_count >= 3 {
                    self.confirm_count = 0;
                    self.phase = AlertLatch::Candidate;
                }
            }
            AlertLatch::Candidate => {
                if condition_present {
                    self.confirm_count += 1;
                } else {
                    self.confirm_count = self.confirm_count.saturating_sub(1);
                }
                if self.confirm_count == 0 {
                    self.phase = AlertLatch::Inactive;
                } else if self.confirm_count >= self.confirm_frames {
                    self.confirm_count = 0;
                    self.phase = AlertLatch::Confirmed;
                    self.pending_event = Some(ClinicalEvent {
                        event_id: format!("{}-{}", self.event_id_prefix, now as u64),
                        camera_id: String::new(),
                        event_type: ClinicalEventType::BedExit,
                        risk_level: 0.0,
                        created_at: now,
                    });
                }
            }
            AlertLatch::Confirmed => {
                self.phase = AlertLatch::Sent;
                self.last_sent_at = Some(now);
                self.cooldown_start = Some(now);
            }
            AlertLatch::Sent => {
                if let Some(start) = self.cooldown_start {
                    if now - start >= self.cooldown_secs {
                        self.phase = AlertLatch::Cooldown;
                    }
                }
            }
            AlertLatch::Cooldown => {
                if !condition_present {
                    self.confirm_count += 1;
                } else {
                    self.confirm_count = 0;
                }
                if self.confirm_count >= self.confirm_frames {
                    self.phase = AlertLatch::Resolved;
                }
            }
            AlertLatch::Resolved => {
                self.phase = AlertLatch::Inactive;
                self.confirm_count = 0;
                self.cooldown_start = None;
            }
        }
    }

    fn state(&self) -> AlertLatch {
        self.phase
    }

    fn take_event(&mut self) -> Option<ClinicalEvent> {
        self.pending_event.take()
    }

    fn last_sent_at(&self) -> Option<f64> {
        self.last_sent_at
    }

    fn acknowledge(&mut self, _now: f64) {
        self.phase = AlertLatch::Cooldown;
    }

    fn reconfigure(&mut self, confirm_frames: u64, cooldown_secs: f64) {
        self.confirm_frames = confirm_frames;
        self.cooldown_secs = cooldown_secs;
    }
}
