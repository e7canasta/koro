use std::collections::HashMap;

use crate::agents::posture::TorsoAngleClassifier;
use crate::traits::facts::ClinicalFactComputer;
use crate::traits::posture::PostureClassifier;
use crate::types::{ClinicalFact, FrameObservations, PostureClass, ValidatedContext};

#[derive(Debug)]
pub struct DefaultFactComputer {
    first_seen: HashMap<u32, f64>,
    posture_classifier: TorsoAngleClassifier,
}

impl DefaultFactComputer {
    pub fn new() -> Self {
        Self {
            first_seen: HashMap::new(),
            posture_classifier: TorsoAngleClassifier::new(),
        }
    }
}

impl Default for DefaultFactComputer {
    fn default() -> Self {
        Self::new()
    }
}

impl ClinicalFactComputer for DefaultFactComputer {
    fn compute(
        &mut self,
        observations: &FrameObservations,
        context: &ValidatedContext,
        now: f64,
    ) -> Vec<ClinicalFact> {
        let mut facts = Vec::new();

        for person in &observations.persons {
            let tid = match person.track_id {
                Some(t) => t,
                None => continue,
            };

            let time_in_room = self.time_in_room(tid, now);
            let pose_obs = observations.poses.iter().find(|p| p.track_id == Some(tid));
            let posture = pose_obs
                .map(|p| self.posture_classifier.classify(&p.keypoints))
                .unwrap_or(PostureClass::Unknown);
            let is_horizontal = posture == PostureClass::Horizontal;
            let anchor_in_bed = check_anchor_in_bed(person.bbox, context);
            let just_entered = !self.first_seen.contains_key(&tid);

            if just_entered {
                self.first_seen.insert(tid, now);
            }

            facts.push(ClinicalFact {
                track_id: tid,
                time_in_room,
                is_horizontal,
                anchor_in_bed,
                just_entered,
                is_absent: false,
            });
        }

        facts
    }
}

impl DefaultFactComputer {
    fn time_in_room(&self, track_id: u32, now: f64) -> f64 {
        self.first_seen
            .get(&track_id)
            .map(|&start| (now - start).max(0.0))
            .unwrap_or(0.0)
    }
}

fn check_anchor_in_bed(bbox: crate::types::ImageRect, context: &ValidatedContext) -> bool {
    let inner = match &context.bed_zones {
        Some(z) => &z.inner,
        None => return false,
    };
    if inner.len() < 3 {
        return false;
    }
    let cx = (bbox.x1 + bbox.x2) / 2.0;
    let cy = (bbox.y1 + bbox.y2) / 2.0;
    point_in_polygon(cx, cy, inner)
}

fn point_in_polygon(px: f32, py: f32, polygon: &[crate::types::ImagePoint]) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut inside = false;
    let n = polygon.len();
    let mut j = n - 1;
    for i in 0..n {
        let xi = polygon[i].x;
        let yi = polygon[i].y;
        let xj = polygon[j].x;
        let yj = polygon[j].y;
        if (yi > py) != (yj > py) && px < (xj - xi) * (py - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}
