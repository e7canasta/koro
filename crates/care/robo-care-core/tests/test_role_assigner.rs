use robo_care_core::agents::PriorityRoleAssigner;
use robo_care_core::traits::RoleAssigner;
use robo_care_core::types::RoleState;

fn fact(
    track_id: u32,
    anchor_in_bed: bool,
    is_horizontal: bool,
    time_in_room: f64,
    just_entered: bool,
    is_absent: bool,
) -> robo_care_core::types::ClinicalFact {
    robo_care_core::types::ClinicalFact {
        track_id,
        time_in_room,
        is_horizontal,
        anchor_in_bed,
        just_entered,
        is_absent,
    }
}

fn absent(track_id: u32) -> robo_care_core::types::ClinicalFact {
    fact(track_id, false, false, 0.0, false, true)
}

#[test]
fn starts_unassigned() {
    let mut ra = PriorityRoleAssigner::new(6, 60);
    assert_eq!(ra.resident_track_id(), None);
    assert_eq!(ra.assignment().state, RoleState::Unassigned);
}

#[test]
fn e1_single_person_enters_empty_room() {
    let mut ra = PriorityRoleAssigner::new(6, 60);
    let facts = vec![fact(1, false, false, 1.0, true, false)];

    // With room_was_empty=true → confirmation=3 frames
    for _ in 0..2 {
        ra.observe(&facts, true);
        assert_eq!(ra.resident_track_id(), None);
    }
    ra.observe(&facts, true);
    assert_eq!(ra.resident_track_id(), Some(1));
}

#[test]
fn e2_staff_enters_while_resident_in_bed() {
    let mut ra = PriorityRoleAssigner::new(6, 60);
    // Resident is track 1 (anchor_in_bed=true)
    // Staff is track 2 (just_entered=true, anchor_in_bed=false)
    let facts = vec![
        fact(1, true, false, 100.0, false, false),
        fact(2, false, false, 1.0, true, false),
    ];

    // Confirm assignment with 6 frames
    for _ in 0..5 {
        ra.observe(&facts, false);
    }
    ra.observe(&facts, false);
    // anchor_in_bed wins → track 1
    assert_eq!(ra.resident_track_id(), Some(1));
}

#[test]
fn e3_two_standing_longest_stays() {
    let mut ra = PriorityRoleAssigner::new(6, 60);
    let facts = vec![
        fact(1, false, false, 50.0, false, false),
        fact(2, false, false, 10.0, false, false),
    ];

    for _ in 0..5 {
        ra.observe(&facts, false);
    }
    ra.observe(&facts, false);
    // time_in_room wins → track 1 (50s > 10s)
    assert_eq!(ra.resident_track_id(), Some(1));
}

#[test]
fn e4_resident_leaves_briefly_stays_assigned() {
    let mut ra = PriorityRoleAssigner::new(6, 60);
    let facts_one = vec![fact(1, false, false, 1.0, true, false)];
    for _ in 0..6 {
        ra.observe(&facts_one, true);
    }
    assert_eq!(ra.resident_track_id(), Some(1));

    // Resident absent for a few frames → track_id preserved, lost count increases
    let facts_none: Vec<robo_care_core::types::ClinicalFact> = vec![];
    for _ in 0..30 {
        ra.observe(&facts_none, false);
        assert_eq!(ra.resident_track_id(), Some(1));
        assert!(ra.lost_frame_count() > 0);
    }
}

#[test]
fn e4_resident_lost_timeout_after_many_absent_frames() {
    let mut ra = PriorityRoleAssigner::new(6, 60);
    let facts_one = vec![fact(1, false, false, 1.0, true, false)];
    for _ in 0..6 {
        ra.observe(&facts_one, true);
    }
    assert_eq!(ra.resident_track_id(), Some(1));

    let facts_none: Vec<robo_care_core::types::ClinicalFact> = vec![];
    for _ in 0..61 {
        ra.observe(&facts_none, false);
    }
    // After lost_timeout + extra frames, state should become Lost
    assert_eq!(ra.assignment().state, RoleState::Lost);
}

#[test]
fn e5_staff_leaves_resident_remains() {
    let mut ra = PriorityRoleAssigner::new(6, 60);
    let facts = vec![
        fact(1, true, false, 100.0, false, false),
        fact(2, false, false, 5.0, true, false),
    ];
    for _ in 0..6 {
        ra.observe(&facts, false);
    }
    assert_eq!(ra.resident_track_id(), Some(1));

    // Staff leaves
    let facts_one = vec![fact(1, true, false, 110.0, false, false)];
    ra.observe(&facts_one, false);
    assert_eq!(ra.resident_track_id(), Some(1));
}

#[test]
fn e6_brief_visitor_does_not_displace() {
    let mut ra = PriorityRoleAssigner::new(6, 60);
    // Resident established with time
    let facts = vec![
        fact(1, false, false, 200.0, false, false),
        fact(2, false, false, 5.0, true, false),
    ];
    for _ in 0..6 {
        ra.observe(&facts, false);
    }
    // time_in_room wins → resident stays
    assert_eq!(ra.resident_track_id(), Some(1));
}

#[test]
fn anchor_in_bed_wins_over_horizontal() {
    let mut ra = PriorityRoleAssigner::new(6, 60);
    let facts = vec![
        fact(1, true, false, 10.0, false, false),
        fact(2, false, true, 10.0, false, false),
    ];
    for _ in 0..6 {
        ra.observe(&facts, false);
    }
    assert_eq!(ra.resident_track_id(), Some(1));
}

#[test]
fn horizontal_wins_over_time() {
    let mut ra = PriorityRoleAssigner::new(6, 60);
    let facts = vec![
        fact(1, false, false, 100.0, false, false),
        fact(2, false, true, 5.0, false, false),
    ];
    for _ in 0..6 {
        ra.observe(&facts, false);
    }
    assert_eq!(ra.resident_track_id(), Some(2));
}

#[test]
fn reset_clears_assignment() {
    let mut ra = PriorityRoleAssigner::new(6, 60);
    let facts = vec![fact(1, false, false, 1.0, true, false)];
    for _ in 0..6 {
        ra.observe(&facts, true);
    }
    assert_eq!(ra.resident_track_id(), Some(1));
    ra.reset();
    assert_eq!(ra.resident_track_id(), None);
    assert_eq!(ra.assignment().state, RoleState::Unassigned);
}

#[test]
fn lost_frame_count_increments() {
    let mut ra = PriorityRoleAssigner::new(6, 60);
    let facts = vec![fact(1, false, false, 1.0, true, false)];
    for _ in 0..6 {
        ra.observe(&facts, true);
    }
    assert_eq!(ra.lost_frame_count(), 0);

    // Resident absent — lost counter should increase
    ra.observe(&[], false);
    assert!(ra.lost_frame_count() > 0);
}
