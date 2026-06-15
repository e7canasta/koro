use std::collections::{HashMap, HashSet};

use crate::stream_session::{DetectionInfo, KeypointInfo};

// ── Freshness ─────────────────────────────────
// Lifecycle states for the green "new detection" border.
// New → Fading → Stale (2-frame decay, Jobs: "the border breathes")

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Freshness {
    New,
    Fading,
    Stale,
}

impl Freshness {
    pub(crate) fn border_alpha(self) -> f32 {
        match self {
            Freshness::New => 0.60,
            Freshness::Fading => 0.18,
            Freshness::Stale => 0.0,
        }
    }
}

// ── Detection list state ──────────────────────
// Co-owns expansion, freshness tracking, phantom keypoints.
// Extracted from DetectionPanel when the 3rd HashSet appeared.
// Vernon: "aggregate what changes together"

#[derive(Default)]
pub(crate) struct DetectionListState {
    pub(crate) expanded: HashSet<String>,
    previous_ids: HashSet<String>,
    fresh_ids: HashSet<String>,
    fading_ids: HashSet<String>,
    previous_keypoints: HashMap<String, Vec<KeypointInfo>>,
    phantom_keypoints: HashMap<String, Vec<KeypointInfo>>,
}

impl DetectionListState {
    pub(crate) fn update(&mut self, detections: &[DetectionInfo]) {
        let current_ids: HashSet<String> =
            detections.iter().map(|d| d.detection_id.clone()).collect();

        // Rotate: fresh → fading (one-frame decay)
        self.fading_ids = std::mem::take(&mut self.fresh_ids);

        // New fresh: in current but not in previous
        self.fresh_ids = current_ids
            .difference(&self.previous_ids)
            .cloned()
            .collect();

        // Safety: don't show as fading if also fresh
        self.fading_ids = self
            .fading_ids
            .difference(&self.fresh_ids)
            .cloned()
            .collect();

        self.previous_ids = current_ids;

        // ── Phantom keypoints: existed last frame, gone or low-conf now ──
        self.phantom_keypoints.clear();
        for (det_id, prev_kps) in &self.previous_keypoints {
            let current_kps = detections
                .iter()
                .find(|d| d.detection_id == *det_id)
                .map(|d| &d.keypoints);
            if let Some(cur) = current_kps {
                for prev in prev_kps {
                    if prev.confidence < 0.3 {
                        continue;
                    }
                    let still_here = cur
                        .iter()
                        .any(|k| k.label == prev.label && k.confidence >= 0.3);
                    if !still_here {
                        self.phantom_keypoints
                            .entry(det_id.clone())
                            .or_default()
                            .push(prev.clone());
                    }
                }
            }
        }

        // Save current keypoints for next frame's phantom check
        self.previous_keypoints.clear();
        for det in detections {
            self.previous_keypoints
                .insert(det.detection_id.clone(), det.keypoints.clone());
        }
    }

    pub(crate) fn is_expanded(&self, id: &str) -> bool {
        self.expanded.contains(id)
    }

    pub(crate) fn toggle_expanded(&mut self, id: String) {
        if self.expanded.contains(&id) {
            self.expanded.remove(&id);
        } else {
            self.expanded.insert(id);
        }
    }

    pub(crate) fn freshness(&self, id: &str) -> Freshness {
        if self.fresh_ids.contains(id) {
            Freshness::New
        } else if self.fading_ids.contains(id) {
            Freshness::Fading
        } else {
            Freshness::Stale
        }
    }

    pub(crate) fn phantoms_for(&self, id: &str) -> Option<&[KeypointInfo]> {
        self.phantom_keypoints.get(id).map(|v| v.as_slice())
    }
}
