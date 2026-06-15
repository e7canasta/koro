use crate::types::{ClinicalFact, FrameObservations, ValidatedContext};

pub trait ClinicalFactComputer: Send + Sync + std::fmt::Debug {
    fn compute(
        &mut self,
        observations: &FrameObservations,
        context: &ValidatedContext,
        now: f64,
    ) -> Vec<ClinicalFact>;
}
