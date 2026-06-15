use robo_care_core::RiskEvaluator;
use robo_care_core::agents::AnatomyOfFallsRiskEvaluator;
use robo_care_core::types::{ResidentState, RiskInput};

fn input_default() -> RiskInput {
    RiskInput {
        transition_from: ResidentState::InBed,
        transition_to: ResidentState::Standing,
        hour_of_day: 10.0,
        inactivity_secs: 100.0,
        mobility_aid_user: false,
        aid_in_reach: true,
        wheelchair_user: false,
        days_since_last_fall: None,
        sleep_regularity_index: 80.0,
    }
}

#[test]
fn baseline_is_one() {
    let ev = AnatomyOfFallsRiskEvaluator::new();
    let risk = ev.evaluate(&RiskInput {
        transition_from: ResidentState::InBed,
        transition_to: ResidentState::InBed, // no transition
        hour_of_day: 14.0,
        inactivity_secs: 100.0,
        mobility_aid_user: false,
        aid_in_reach: true,
        wheelchair_user: false,
        days_since_last_fall: None,
        sleep_regularity_index: 80.0,
    });
    // No transition multiplier, afternoon baseline, under 15min inactivity → 1.0
    assert!((risk - 1.0).abs() < 0.01);
}

#[test]
fn bed_exit_is_2_5x() {
    let ev = AnatomyOfFallsRiskEvaluator::new();
    let mut input = input_default();
    input.transition_from = ResidentState::InBed;
    input.transition_to = ResidentState::OutOfBed;
    // 2.5 × 0.93 (morning) × 1.0 (inactivity) × ... ≈ 2.325
    let risk = ev.evaluate(&input);
    assert!((risk - 2.325).abs() < 0.01);
}

#[test]
fn night_increases_63_percent() {
    let ev = AnatomyOfFallsRiskEvaluator::new();
    let mut input = input_default();
    input.transition_to = ResidentState::InBed; // no transition multiplier
    input.hour_of_day = 3.0;
    assert!((ev.evaluate(&input) - 1.63).abs() < 0.01);
}

#[test]
fn morning_decreases_7_percent() {
    let ev = AnatomyOfFallsRiskEvaluator::new();
    let mut input = input_default();
    input.transition_to = ResidentState::InBed;
    input.hour_of_day = 10.0;
    assert!((ev.evaluate(&input) - 0.93).abs() < 0.01);
}

#[test]
fn inactivity_over_1h_is_2_4x() {
    let ev = AnatomyOfFallsRiskEvaluator::new();
    let mut input = input_default();
    input.transition_to = ResidentState::InBed;
    input.hour_of_day = 14.0; // afternoon baseline
    input.inactivity_secs = 4000.0; // >1h
    assert!((ev.evaluate(&input) - 2.4).abs() < 0.01);
}

#[test]
fn mobility_aid_user_without_aid_is_3_2x() {
    let ev = AnatomyOfFallsRiskEvaluator::new();
    let mut input = input_default();
    input.transition_to = ResidentState::InBed;
    input.hour_of_day = 14.0;
    input.mobility_aid_user = true;
    input.aid_in_reach = false;
    assert!((ev.evaluate(&input) - 3.2).abs() < 0.01);
}

#[test]
fn wheelchair_user_bed_exit_is_5_3x() {
    let ev = AnatomyOfFallsRiskEvaluator::new();
    let mut input = input_default();
    // 2.5 (bed exit) × 2.1 (wheelchair) × 0.93 (morning) × 1.0 = 4.875
    // Wait: wheelchair is 2.1x on top of the transition 2.5x + time of day 0.93
    // 2.5 × 0.93 × 2.1 = 4.8825
    input.wheelchair_user = true;
    assert!((ev.evaluate(&input) - 4.8825).abs() < 0.02);
}

#[test]
fn fall_in_last_90_days_is_5x() {
    let ev = AnatomyOfFallsRiskEvaluator::new();
    let mut input = input_default();
    input.transition_to = ResidentState::InBed;
    input.hour_of_day = 14.0;
    input.days_since_last_fall = Some(30);
    assert!((ev.evaluate(&input) - 5.0).abs() < 0.01);
}

#[test]
fn fall_over_90_days_ago_no_penalty() {
    let ev = AnatomyOfFallsRiskEvaluator::new();
    let mut input = input_default();
    input.transition_to = ResidentState::InBed;
    input.hour_of_day = 14.0;
    input.days_since_last_fall = Some(100);
    assert!((ev.evaluate(&input) - 1.0).abs() < 0.01);
}

#[test]
fn sleep_sri_low_is_2x() {
    let ev = AnatomyOfFallsRiskEvaluator::new();
    let mut input = input_default();
    input.transition_to = ResidentState::InBed;
    input.hour_of_day = 14.0;
    input.sleep_regularity_index = 5.0;
    assert!((ev.evaluate(&input) - 2.0).abs() < 0.01);
}

#[test]
fn sleep_sri_medium_is_1_5x() {
    let ev = AnatomyOfFallsRiskEvaluator::new();
    let mut input = input_default();
    input.transition_to = ResidentState::InBed;
    input.hour_of_day = 14.0;
    input.sleep_regularity_index = 50.0;
    assert!((ev.evaluate(&input) - 1.5).abs() < 0.01);
}

#[test]
fn model_name_is_anatomy_of_falls() {
    let ev = AnatomyOfFallsRiskEvaluator::new();
    assert_eq!(ev.model_name(), "anatomy_of_falls");
}
