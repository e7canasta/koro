use crate::types::{BedState, ContextHealth, ValidatedContext};

pub trait ContextGuardian: Send + Sync + std::fmt::Debug {
    fn evaluate(&mut self, context: &ValidatedContext, now: f64) -> ContextHealth;
    fn bed_state(&self) -> BedState;
    fn request_refresh(&mut self, entity: &str, now: f64);
}
