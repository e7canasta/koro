use std::collections::HashMap;

use crate::types::{HysteresisPosition, ResidentObservation, ResidentState, ValidatedContext};

pub trait ResidentAgent: Send + Sync + std::fmt::Debug {
    fn observe(&mut self, resident_obs: &ResidentObservation, context: &ValidatedContext);
    fn state(&self) -> ResidentState;
    fn hysteresis_position(&self) -> HysteresisPosition;
    fn confirmation_counters(&self) -> HashMap<String, u64>;
    fn time_in_current_state(&self, now: f64) -> f64;
    fn reset(&mut self);
}
