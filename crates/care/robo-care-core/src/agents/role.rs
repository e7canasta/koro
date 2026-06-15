use std::collections::HashMap;

use crate::traits::role::RoleAssigner;
use crate::types::{ClinicalFact, RoleAssignment, RoleState};

#[derive(Debug)]
pub struct PriorityRoleAssigner {
    assignment: RoleAssignment,
    first_seen: HashMap<u32, f64>,
    lost_frame_count: u64,
    lost_timeout_frames: u64,
    confirm_target: Option<u32>,
    confirm_counter: u64,
    assign_confirm_frames: u64,
}

impl PriorityRoleAssigner {
    pub fn new(assign_confirm_frames: u64, lost_timeout_frames: u64) -> Self {
        Self {
            assignment: RoleAssignment::default(),
            first_seen: HashMap::new(),
            lost_frame_count: 0,
            lost_timeout_frames,
            confirm_target: None,
            confirm_counter: 0,
            assign_confirm_frames,
        }
    }
}

impl Default for PriorityRoleAssigner {
    fn default() -> Self {
        Self::new(6, 60)
    }
}

impl RoleAssigner for PriorityRoleAssigner {
    fn observe(&mut self, facts: &[ClinicalFact], room_was_empty: bool) {
        let visible: Vec<&ClinicalFact> = facts.iter().filter(|f| !f.is_absent).collect();
        let absent: Vec<&ClinicalFact> = facts.iter().filter(|f| f.is_absent).collect();

        // Track first-seen times for time_in_room
        for fact in &visible {
            self.first_seen.entry(fact.track_id).or_insert(0.0);
        }

        // E1: first person enters empty room → faster confirmation
        let conf_required = if room_was_empty && visible.len() == 1 {
            (self.assign_confirm_frames / 2).max(1)
        } else {
            self.assign_confirm_frames
        };

        match self.assignment.state {
            RoleState::Unassigned => {
                if !visible.is_empty() {
                    let best = pick_best(&visible);
                    if self.confirm_target == Some(best.track_id) {
                        self.confirm_counter += 1;
                    } else {
                        self.confirm_target = Some(best.track_id);
                        self.confirm_counter = 1;
                    }

                    if self.confirm_counter >= conf_required {
                        let tid = best.track_id;
                        self.assignment = RoleAssignment {
                            state: RoleState::Assigned,
                            resident_track_id: Some(tid),
                            lost_frame_count: 0,
                            assigned_at: Some(0.0),
                        };
                        self.confirm_target = None;
                        self.confirm_counter = 0;
                    }
                }
            }
            RoleState::Assigned => {
                let resident_tid = self.assignment.resident_track_id;
                let is_absent = resident_tid.map_or(false, |tid| {
                    // Absent fact exists, OR no visible facts at all (person_count=0)
                    absent.iter().any(|f| f.track_id == tid) || visible.is_empty()
                });

                if is_absent {
                    self.lost_frame_count += 1;
                    if self.lost_frame_count > self.lost_timeout_frames {
                        // Lost timeout reached → check if there's someone else to assign
                        if visible.is_empty() {
                            self.assignment.state = RoleState::Lost;
                        } else {
                            let best = pick_best(&visible);
                            self.assignment = RoleAssignment {
                                state: RoleState::Assigned,
                                resident_track_id: Some(best.track_id),
                                lost_frame_count: 0,
                                assigned_at: Some(0.0),
                            };
                            self.lost_frame_count = 0;
                        }
                    }
                } else {
                    self.lost_frame_count = 0;
                }
            }
            RoleState::Lost => {
                self.lost_frame_count += 1;
                if self.lost_frame_count > self.lost_timeout_frames + 60 && visible.is_empty() {
                    self.assignment.state = RoleState::Unassigned;
                    self.assignment.resident_track_id = None;
                    self.lost_frame_count = 0;
                } else if !visible.is_empty() {
                    let best = pick_best(&visible);
                    self.assignment = RoleAssignment {
                        state: RoleState::Assigned,
                        resident_track_id: Some(best.track_id),
                        lost_frame_count: 0,
                        assigned_at: Some(0.0),
                    };
                    self.lost_frame_count = 0;
                }
            }
        }
    }

    fn assignment(&self) -> &RoleAssignment {
        &self.assignment
    }

    fn resident_track_id(&self) -> Option<u32> {
        self.assignment.resident_track_id
    }

    fn lost_frame_count(&self) -> u64 {
        self.lost_frame_count
    }

    fn reset(&mut self) {
        self.assignment = RoleAssignment::default();
        self.first_seen.clear();
        self.lost_frame_count = 0;
    }
}

fn pick_best<'a>(facts: &[&'a ClinicalFact]) -> &'a ClinicalFact {
    // Priority: anchor_in_bed > is_horizontal > longest time_in_room > just_entered
    facts
        .iter()
        .max_by(|a, b| {
            a.anchor_in_bed
                .cmp(&b.anchor_in_bed)
                .then(a.is_horizontal.cmp(&b.is_horizontal))
                .then(a.time_in_room.partial_cmp(&b.time_in_room).unwrap())
                .then(b.just_entered.cmp(&a.just_entered)) // prefer established
        })
        .copied()
        .unwrap_or(&facts[0])
}
