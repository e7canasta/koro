use robo_care_core::RoomAgent;
use robo_care_core::agents::HysteresisRoomAgent;
use robo_care_core::types::RoomState;

#[test]
fn starts_unknown() {
    let agent = HysteresisRoomAgent::new(6, 36);
    assert_eq!(agent.state(), RoomState::Unknown);
}

#[test]
fn single_person_becomes_occupied_candidate() {
    let mut agent = HysteresisRoomAgent::new(6, 36);
    agent.observe(1);
    assert_eq!(agent.state(), RoomState::OccupiedCandidate);
}

#[test]
fn confirmed_occupied_after_six_frames() {
    let mut agent = HysteresisRoomAgent::new(6, 36);
    for _ in 0..5 {
        agent.observe(1);
        assert_eq!(agent.state(), RoomState::OccupiedCandidate);
    }
    agent.observe(1);
    assert_eq!(agent.state(), RoomState::Occupied);
}

#[test]
fn empty_candidate_after_person_leaves() {
    let mut agent = HysteresisRoomAgent::new(6, 36);
    // First enter occupied state
    for _ in 0..6 {
        agent.observe(1);
    }
    assert_eq!(agent.state(), RoomState::Occupied);

    agent.observe(0);
    assert_eq!(agent.state(), RoomState::EmptyCandidate);
}

#[test]
fn confirmed_empty_after_36_frames() {
    let mut agent = HysteresisRoomAgent::new(6, 36);
    // Go to occupied, then empty
    for _ in 0..6 {
        agent.observe(1);
    }
    for _ in 0..35 {
        agent.observe(0);
        assert_eq!(agent.state(), RoomState::EmptyCandidate);
    }
    agent.observe(0);
    assert_eq!(agent.state(), RoomState::Empty);
}

#[test]
fn multi_person_activity_is_immediate() {
    let mut agent = HysteresisRoomAgent::new(6, 36);
    agent.observe(2);
    assert_eq!(agent.state(), RoomState::MultiPersonActivity);
}

#[test]
fn multi_person_back_to_occupied() {
    let mut agent = HysteresisRoomAgent::new(6, 36);
    agent.observe(2);
    assert_eq!(agent.state(), RoomState::MultiPersonActivity);
    // After multi-person, 1 person for enough frames → Occupied
    for _ in 0..6 {
        agent.observe(1);
    }
    assert_eq!(agent.state(), RoomState::Occupied);
}

#[test]
fn occupied_frames_reset_when_empty() {
    let mut agent = HysteresisRoomAgent::new(6, 36);
    // 3 frames with person
    for _ in 0..3 {
        agent.observe(1);
    }
    assert_eq!(agent.state(), RoomState::OccupiedCandidate);
    // 1 empty frame resets
    agent.observe(0);
    assert_eq!(agent.state(), RoomState::EmptyCandidate);
    // person comes back — must count 6 again
    for _ in 0..5 {
        agent.observe(1);
        assert_eq!(agent.state(), RoomState::OccupiedCandidate);
    }
    agent.observe(1);
    assert_eq!(agent.state(), RoomState::Occupied);
}

#[test]
fn counters_are_accessible() {
    let mut agent = HysteresisRoomAgent::new(6, 36);
    agent.observe(1);
    agent.observe(1);
    let c = agent.counters();
    assert_eq!(c.occupied_frames, 2);
    assert_eq!(c.empty_frames, 0);
}

#[test]
fn reset_clears_state() {
    let mut agent = HysteresisRoomAgent::new(6, 36);
    for _ in 0..10 {
        agent.observe(1);
    }
    assert_eq!(agent.state(), RoomState::Occupied);
    agent.reset();
    assert_eq!(agent.state(), RoomState::Unknown);
    let c = agent.counters();
    assert_eq!(c.occupied_frames, 0);
    assert_eq!(c.empty_frames, 0);
}
