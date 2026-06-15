use robo_care_core::LatchManager;
use robo_care_core::agents::CountingLatchManager;
use robo_care_core::types::AlertLatch;

#[test]
fn starts_inactive() {
    let latch = CountingLatchManager::new(6, 60.0, "test".into());
    assert_eq!(latch.state(), AlertLatch::Inactive);
}

#[test]
fn inactive_to_candidate_after_3_frames() {
    let mut latch = CountingLatchManager::new(6, 60.0, "test".into());
    latch.observe(true, 1.0);
    assert_eq!(latch.state(), AlertLatch::Inactive);
    latch.observe(true, 2.0);
    assert_eq!(latch.state(), AlertLatch::Inactive);
    latch.observe(true, 3.0);
    assert_eq!(latch.state(), AlertLatch::Candidate);
}

#[test]
fn inactive_back_to_zero_on_false() {
    let mut latch = CountingLatchManager::new(6, 60.0, "test".into());
    latch.observe(true, 1.0); // count=1
    latch.observe(false, 2.0); // count=0
    latch.observe(false, 3.0); // count=0 (saturating_sub)
    latch.observe(true, 4.0); // count=1 again
    assert_eq!(latch.state(), AlertLatch::Inactive);
}

#[test]
fn candidate_to_inactive_when_count_drops_to_zero() {
    let mut latch = CountingLatchManager::new(6, 60.0, "test".into());
    // Become candidate
    for _ in 0..3 {
        latch.observe(true, 0.0);
    }
    assert_eq!(latch.state(), AlertLatch::Candidate);
    // False frames drop count
    latch.observe(false, 0.0); // count=2 (was 3, now -1)
    latch.observe(false, 0.0); // count=1
    latch.observe(false, 0.0); // count=0 → back to Inactive
    assert_eq!(latch.state(), AlertLatch::Inactive);
}

#[test]
fn candidate_to_confirmed_after_confirm_frames() {
    let mut latch = CountingLatchManager::new(6, 60.0, "test".into());
    // Become candidate (3 warmup)
    for _ in 0..3 {
        latch.observe(true, 0.0);
    }
    assert_eq!(latch.state(), AlertLatch::Candidate);
    // 6 more confirm frames
    for _ in 0..5 {
        latch.observe(true, 0.0);
        assert_eq!(latch.state(), AlertLatch::Candidate);
    }
    latch.observe(true, 0.0);
    assert_eq!(latch.state(), AlertLatch::Confirmed);
}

#[test]
fn confirmed_emits_event() {
    let mut latch = CountingLatchManager::new(6, 60.0, "test".into());
    // Go to confirmed
    for _ in 0..3 {
        latch.observe(true, 0.0);
    }
    for _ in 0..6 {
        latch.observe(true, 0.0);
    }
    assert_eq!(latch.state(), AlertLatch::Confirmed);
    assert!(latch.take_event().is_some());
}

#[test]
fn confirmed_to_sent_after_take_event() {
    let mut latch = CountingLatchManager::new(6, 60.0, "test".into());
    for _ in 0..9 {
        latch.observe(true, 0.0);
    }
    assert_eq!(latch.state(), AlertLatch::Confirmed);
    let event = latch.take_event();
    assert!(event.is_some());
    // After observe, transitions to Sent
    latch.observe(true, 0.0);
    assert_eq!(latch.state(), AlertLatch::Sent);
}

#[test]
fn sent_to_cooldown_after_duration() {
    let mut latch = CountingLatchManager::new(6, 10.0, "test".into());
    // Go to sent
    for _ in 0..9 {
        latch.observe(true, 0.0);
    }
    latch.take_event();
    latch.observe(true, 5.0);
    assert_eq!(latch.state(), AlertLatch::Sent);

    latch.observe(true, 20.0); // > 10s cooldown
    assert_eq!(latch.state(), AlertLatch::Cooldown);
}

#[test]
fn cooldown_to_resolved_after_6_stable_frames() {
    let mut latch = CountingLatchManager::new(6, 5.0, "test".into());
    for _ in 0..9 {
        latch.observe(true, 0.0);
    }
    latch.take_event();
    latch.observe(true, 10.0); // Confirmed → Sent, cooldown_start=10.0
    latch.observe(true, 16.0); // Sent → Cooldown (16-10 >= 5.0)
    assert_eq!(latch.state(), AlertLatch::Cooldown);

    // 6 false frames
    for _ in 0..5 {
        latch.observe(false, 10.0);
        assert_eq!(latch.state(), AlertLatch::Cooldown);
    }
    latch.observe(false, 10.0);
    assert_eq!(latch.state(), AlertLatch::Resolved);
}

#[test]
fn resolved_to_inactive() {
    let mut latch = CountingLatchManager::new(6, 5.0, "test".into());
    for _ in 0..9 {
        latch.observe(true, 0.0);
    }
    latch.take_event();
    latch.observe(true, 10.0); // Confirmed → Sent
    latch.observe(true, 16.0); // Sent → Cooldown
    for _ in 0..6 {
        latch.observe(false, 16.0); // → Resolved
    }
    latch.observe(false, 16.0); // → Inactive
    assert_eq!(latch.state(), AlertLatch::Inactive);
}

#[test]
fn acknowledge_forces_cooldown() {
    let mut latch = CountingLatchManager::new(6, 60.0, "test".into());
    for _ in 0..9 {
        latch.observe(true, 0.0);
    }
    latch.take_event();
    latch.observe(true, 0.0); // → Sent
    latch.acknowledge(0.0);
    assert_eq!(latch.state(), AlertLatch::Cooldown);
}

#[test]
fn reconfigure_updates_thresholds() {
    let mut latch = CountingLatchManager::new(6, 60.0, "test".into());
    latch.reconfigure(10, 30.0);
    // State should still be Inactive
    assert_eq!(latch.state(), AlertLatch::Inactive);
    // verify: confirm count still works with new threshold
    for _ in 0..3 {
        latch.observe(true, 0.0);
    }
    assert_eq!(latch.state(), AlertLatch::Candidate);
    // Need 10 more to confirm now (was 6)
    for _ in 0..9 {
        latch.observe(true, 0.0);
        assert_eq!(latch.state(), AlertLatch::Candidate);
    }
    latch.observe(true, 0.0);
    assert_eq!(latch.state(), AlertLatch::Confirmed);
}

#[test]
fn last_sent_at_is_none_initially() {
    let latch = CountingLatchManager::new(6, 60.0, "test".into());
    assert_eq!(latch.last_sent_at(), None);
}
