use crate::traits::risk::RiskEvaluator;
use crate::types::{ResidentState, RiskInput};

#[derive(Debug)]
pub struct AnatomyOfFallsRiskEvaluator;

impl AnatomyOfFallsRiskEvaluator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for AnatomyOfFallsRiskEvaluator {
    fn default() -> Self {
        Self::new()
    }
}

impl RiskEvaluator for AnatomyOfFallsRiskEvaluator {
    fn evaluate(&self, input: &RiskInput) -> f32 {
        let mut risk = 1.0;

        // Transition type multiplier
        risk *= match (input.transition_from, input.transition_to) {
            (ResidentState::InBed, ResidentState::Standing)
            | (ResidentState::InBed, ResidentState::OutOfBed) => 2.5,
            (ResidentState::SittingEdge, ResidentState::Standing)
            | (ResidentState::SittingEdge, ResidentState::OutOfBed) => 1.6,
            _ => 1.0,
        };

        // Time of day multiplier
        risk *= match input.hour_of_day {
            h if h < 6.0 => 1.63,
            h if h < 12.0 => 0.93,
            h if h < 18.0 => 1.0,
            _ => 1.18,
        };

        // Inactivity multiplier
        risk *= match input.inactivity_secs {
            t if t > 3600.0 => 2.4,
            t if t > 1800.0 => 1.5,
            t if t > 900.0 => 1.4,
            _ => 1.0,
        };

        // Walking aid multiplier
        if input.mobility_aid_user && !input.aid_in_reach {
            risk *= 3.2;
        }

        // Wheelchair multiplier
        if input.wheelchair_user
            && matches!(
                (input.transition_from, input.transition_to),
                (ResidentState::InBed, ResidentState::Standing)
                    | (ResidentState::InBed, ResidentState::OutOfBed)
            )
        {
            risk *= 2.1;
        }

        // Fall history multiplier
        if let Some(days) = input.days_since_last_fall {
            if days < 90 {
                risk *= 5.0;
            }
        }

        // Sleep regularity multiplier
        risk *= match input.sleep_regularity_index {
            s if s < 10.0 => 2.0,
            s if s < 70.0 => 1.5,
            _ => 1.0,
        };

        risk
    }

    fn model_name(&self) -> &str {
        "anatomy_of_falls"
    }
}
