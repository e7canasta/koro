use crate::types::RiskInput;

pub trait RiskEvaluator: Send + Sync + std::fmt::Debug {
    fn evaluate(&self, input: &RiskInput) -> f32;
    fn model_name(&self) -> &str;
}
