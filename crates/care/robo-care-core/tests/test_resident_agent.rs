use robo_care_core::ResidentAgent;
use robo_care_core::agents::HysteresisResidentAgent;
use robo_care_core::types::{
    BedZones, ImagePoint, ImageRect, PostureClass, ResidentObservation, ResidentState,
    ValidatedContext,
};

fn make_context() -> ValidatedContext {
    ValidatedContext {
        bed: None,
        bed_zones: Some(BedZones {
            inner: vec![
                ImagePoint { x: 0.2, y: 0.3 },
                ImagePoint { x: 0.8, y: 0.3 },
                ImagePoint { x: 0.8, y: 0.7 },
                ImagePoint { x: 0.2, y: 0.7 },
            ],
            nominal: vec![
                ImagePoint { x: 0.1, y: 0.2 },
                ImagePoint { x: 0.9, y: 0.2 },
                ImagePoint { x: 0.9, y: 0.8 },
                ImagePoint { x: 0.1, y: 0.8 },
            ],
            outer: vec![
                ImagePoint { x: 0.0, y: 0.1 },
                ImagePoint { x: 1.0, y: 0.1 },
                ImagePoint { x: 1.0, y: 0.9 },
                ImagePoint { x: 0.0, y: 0.9 },
            ],
        }),
        mobility_aids: vec![],
    }
}

fn make_obs(anchor_x: f32, anchor_y: f32, posture: PostureClass) -> ResidentObservation {
    ResidentObservation {
        track_id: 1,
        anchor: ImagePoint {
            x: anchor_x,
            y: anchor_y,
        },
        posture,
        bbox: ImageRect {
            x1: 0.1,
            y1: 0.1,
            x2: 0.9,
            y2: 0.9,
        },
        visible: true,
    }
}

#[test]
fn starts_unknown() {
    let agent = HysteresisResidentAgent::new();
    assert_eq!(agent.state(), ResidentState::Unknown);
}

#[test]
fn horizontal_in_inner_zone_becomes_in_bed_candidate() {
    let mut agent = HysteresisResidentAgent::new();
    let ctx = make_context();
    let obs = make_obs(0.5, 0.5, PostureClass::Horizontal);
    agent.observe(&obs, &ctx);
    assert_eq!(agent.state(), ResidentState::InBedCandidate);
}

#[test]
fn sitting_in_inner_zone_becomes_sitting_edge_candidate() {
    let mut agent = HysteresisResidentAgent::new();
    let ctx = make_context();
    let obs = make_obs(0.5, 0.5, PostureClass::Sitting);
    agent.observe(&obs, &ctx);
    assert_eq!(agent.state(), ResidentState::SittingEdgeCandidate);
}

#[test]
fn standing_in_inner_zone_becomes_standing_candidate() {
    let mut agent = HysteresisResidentAgent::new();
    let ctx = make_context();
    let obs = make_obs(0.5, 0.5, PostureClass::Standing);
    agent.observe(&obs, &ctx);
    assert_eq!(agent.state(), ResidentState::StandingCandidate);
}

#[test]
fn horizontal_in_outer_zone_becomes_person_down_candidate() {
    let mut agent = HysteresisResidentAgent::new();
    let ctx = make_context();
    // Point OUTSIDE the outer zone (y=0.95 > outer.y_max=0.9)
    let obs = make_obs(0.5, 0.95, PostureClass::Horizontal);
    agent.observe(&obs, &ctx);
    assert_eq!(agent.state(), ResidentState::PersonDownCandidate);
}

#[test]
fn deadband_zone_holds_previous() {
    let mut agent = HysteresisResidentAgent::new();
    let ctx = make_context();
    // First go to in_bed by being in inner zone
    let obs = make_obs(0.5, 0.5, PostureClass::Horizontal);
    agent.observe(&obs, &ctx);
    assert_eq!(agent.state(), ResidentState::InBedCandidate);

    // Move to deadband — should stay as deadband
    // Point at x=0.15, y=0.5 is between inner(0.2) and outer(0.0) → deadband
    let obs = make_obs(0.15, 0.5, PostureClass::Horizontal);
    agent.observe(&obs, &ctx);
    assert_eq!(agent.state(), ResidentState::DeadbandBedEdge);
}

#[test]
fn not_visible_returns_no_person_visible() {
    let mut agent = HysteresisResidentAgent::new();
    let ctx = make_context();
    let mut obs = make_obs(0.5, 0.5, PostureClass::Horizontal);
    obs.visible = false;
    agent.observe(&obs, &ctx);
    assert_eq!(agent.state(), ResidentState::NoPersonVisible);
}

#[test]
fn no_bed_zones_returns_standing_candidate() {
    let mut agent = HysteresisResidentAgent::new();
    let ctx = ValidatedContext {
        bed: None,
        bed_zones: None,
        mobility_aids: vec![],
    };
    let obs = make_obs(0.5, 0.5, PostureClass::Horizontal);
    agent.observe(&obs, &ctx);
    assert_eq!(agent.state(), ResidentState::StandingCandidate);
}

#[test]
fn reset_clears_state() {
    let mut agent = HysteresisResidentAgent::new();
    let ctx = make_context();
    let obs = make_obs(0.5, 0.5, PostureClass::Horizontal);
    agent.observe(&obs, &ctx);
    agent.reset();
    assert_eq!(agent.state(), ResidentState::Unknown);
}

#[test]
fn standing_in_outer_zone_stays_standing_candidate() {
    let mut agent = HysteresisResidentAgent::new();
    let ctx = make_context();
    // Point OUTSIDE the outer zone
    let obs = make_obs(0.5, 0.95, PostureClass::Standing);
    agent.observe(&obs, &ctx);
    assert_eq!(agent.state(), ResidentState::StandingCandidate);
}

#[test]
fn in_bed_confirms_after_frames() {
    let mut agent = HysteresisResidentAgent::new();
    let ctx = make_context();
    let obs = make_obs(0.5, 0.5, PostureClass::Horizontal);
    // Need 6 frames of same candidate to confirm
    for _ in 0..5 {
        agent.observe(&obs, &ctx);
        assert_eq!(agent.state(), ResidentState::InBedCandidate);
    }
    agent.observe(&obs, &ctx);
    assert_eq!(agent.state(), ResidentState::InBed);
}

#[test]
fn person_down_confirms_after_30_frames() {
    let mut agent = HysteresisResidentAgent::new();
    let ctx = make_context();
    // Point OUTSIDE outer zone → PersonDownCandidate
    let obs = make_obs(0.5, 0.95, PostureClass::Horizontal);
    for _ in 0..29 {
        agent.observe(&obs, &ctx);
        assert_eq!(agent.state(), ResidentState::PersonDownCandidate);
    }
    agent.observe(&obs, &ctx);
    assert_eq!(agent.state(), ResidentState::ProlongedFloorOccupancy);
}
