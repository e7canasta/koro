use serde::{Deserialize, Serialize};

use crate::{Detection, SegDetection};

// ── Size unit ────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SizeUnit {
    #[serde(rename = "pixels")]
    Pixels,
    #[serde(rename = "percent")]
    Percentage,
}

impl SizeUnit {
    pub fn label(&self) -> &'static str {
        match self {
            SizeUnit::Pixels => "Pixels",
            SizeUnit::Percentage => "Percent",
        }
    }
}

// ── Class filter types ───────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MaxCountTieBreak {
    #[default]
    #[serde(rename = "confidence")]
    Confidence,
    #[serde(rename = "largest")]
    LargestArea,
    #[serde(rename = "smallest")]
    SmallestArea,
}

impl MaxCountTieBreak {
    pub fn label(&self) -> &'static str {
        match self {
            MaxCountTieBreak::Confidence => "Confidence",
            MaxCountTieBreak::LargestArea => "Largest",
            MaxCountTieBreak::SmallestArea => "Smallest",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum OverlapMode {
    #[default]
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "nms_conf")]
    NmsByConfidence,
    #[serde(rename = "nms_largest")]
    NmsByLargest,
    #[serde(rename = "no_contain")]
    NoContainment,
    #[serde(rename = "nms_and_no_contain")]
    NmsAndNoContainment,
}

impl OverlapMode {
    pub fn label(&self) -> &'static str {
        match self {
            OverlapMode::Off => "Off",
            OverlapMode::NmsByConfidence => "NMS Conf",
            OverlapMode::NmsByLargest => "NMS Largest",
            OverlapMode::NoContainment => "No Contain",
            OverlapMode::NmsAndNoContainment => "Both",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassRule {
    pub class_name: String,
    pub max_count: Option<u32>,
    #[serde(default)]
    pub max_count_tiebreak: MaxCountTieBreak,
    #[serde(default)]
    pub overlap_mode: OverlapMode,
    #[serde(default = "default_overlap_iou")]
    pub overlap_iou_threshold: f32,
}

fn default_overlap_iou() -> f32 {
    0.45
}

// ── ClassRule behavior (DDD: tell, don't ask) ────────────────────────

impl ClassRule {
    /// Apply this rule to segmentation detections in-place.
    /// Returns the number of detections of this class that were removed.
    pub fn apply(&self, segs: &mut Vec<SegDetection>) -> u64 {
        // Collect indices of detections matching this class
        let mut class_idxs: Vec<usize> = segs
            .iter()
            .enumerate()
            .filter(|(_, s)| s.class_name == self.class_name)
            .map(|(i, _)| i)
            .collect();

        if class_idxs.is_empty() {
            return 0;
        }
        let before = class_idxs.len() as u64;

        // ── Max count ──
        if let Some(max_n) = self.max_count {
            if class_idxs.len() > max_n as usize {
                class_idxs.sort_by(|&a, &b| match self.max_count_tiebreak {
                    MaxCountTieBreak::Confidence => segs[b]
                        .confidence
                        .partial_cmp(&segs[a].confidence)
                        .unwrap_or(std::cmp::Ordering::Equal),
                    MaxCountTieBreak::LargestArea => segs[b]
                        .bbox
                        .area()
                        .partial_cmp(&segs[a].bbox.area())
                        .unwrap_or(std::cmp::Ordering::Equal),
                    MaxCountTieBreak::SmallestArea => segs[a]
                        .bbox
                        .area()
                        .partial_cmp(&segs[b].bbox.area())
                        .unwrap_or(std::cmp::Ordering::Equal),
                });
                class_idxs.truncate(max_n as usize);
            }
        }

        // ── Overlap suppression ──
        match self.overlap_mode {
            OverlapMode::Off => {}
            OverlapMode::NmsByConfidence => {
                class_idxs = class_nms(segs, &class_idxs, self.overlap_iou_threshold, |a, b| {
                    b.confidence
                        .partial_cmp(&a.confidence)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
            }
            OverlapMode::NmsByLargest => {
                class_idxs = class_nms(segs, &class_idxs, self.overlap_iou_threshold, |a, b| {
                    b.bbox
                        .area()
                        .partial_cmp(&a.bbox.area())
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
            }
            OverlapMode::NoContainment => {
                class_idxs = class_no_containment(segs, &class_idxs);
            }
            OverlapMode::NmsAndNoContainment => {
                class_idxs = class_nms(segs, &class_idxs, self.overlap_iou_threshold, |a, b| {
                    b.confidence
                        .partial_cmp(&a.confidence)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                class_idxs = class_no_containment(segs, &class_idxs);
            }
        }

        // Rebuild: keep non-class detections + kept class detections (O(n))
        let keep: std::collections::HashSet<usize> = class_idxs.into_iter().collect();
        let class_name = &self.class_name;
        let mut filtered = Vec::with_capacity(segs.len());
        for (i, s) in segs.drain(..).enumerate() {
            if &s.class_name != class_name || keep.contains(&i) {
                filtered.push(s);
            }
        }
        let after = filtered
            .iter()
            .filter(|s| s.class_name == *class_name)
            .count() as u64;
        *segs = filtered;
        before.saturating_sub(after)
    }
}

impl Default for ClassRule {
    fn default() -> Self {
        Self {
            class_name: "person".into(),
            max_count: None,
            max_count_tiebreak: MaxCountTieBreak::Confidence,
            overlap_mode: OverlapMode::Off,
            overlap_iou_threshold: 0.45,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ClassFilterConfig {
    pub enabled: bool,
    #[serde(default)]
    pub rules: Vec<ClassRule>,
}

// ── Filter configuration (domain object with behavior) ───────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilterConfig {
    pub enabled: bool,
    pub size_unit: SizeUnit,

    pub consensus_enabled: bool,
    pub consensus_iou_threshold: f32,

    pub min_bbox_width_px: Option<f32>,
    pub max_bbox_width_px: Option<f32>,
    pub min_bbox_height_px: Option<f32>,
    pub max_bbox_height_px: Option<f32>,
    pub min_bbox_area_px: Option<f32>,
    pub max_bbox_area_px: Option<f32>,

    pub min_bbox_width_pct: Option<f32>,
    pub max_bbox_width_pct: Option<f32>,
    pub min_bbox_height_pct: Option<f32>,
    pub max_bbox_height_pct: Option<f32>,
    pub min_bbox_area_pct: Option<f32>,
    pub max_bbox_area_pct: Option<f32>,

    pub min_mask_area_px: Option<u32>,
    pub max_mask_area_px: Option<u32>,
    pub min_mask_area_pct: Option<f32>,
    pub max_mask_area_pct: Option<f32>,

    pub perspective_enabled: bool,
    pub vanishing_point_y: f32,
    pub far_scale: f32,
    pub near_scale: f32,

    #[serde(default)]
    pub class_filter: ClassFilterConfig,
}

impl Default for FilterConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            size_unit: SizeUnit::Pixels,
            consensus_enabled: false,
            consensus_iou_threshold: 0.3,
            min_bbox_width_px: None,
            max_bbox_width_px: None,
            min_bbox_height_px: None,
            max_bbox_height_px: None,
            min_bbox_area_px: None,
            max_bbox_area_px: None,
            min_bbox_width_pct: None,
            max_bbox_width_pct: None,
            min_bbox_height_pct: None,
            max_bbox_height_pct: None,
            min_bbox_area_pct: None,
            max_bbox_area_pct: None,
            min_mask_area_px: None,
            max_mask_area_px: None,
            min_mask_area_pct: None,
            max_mask_area_pct: None,
            perspective_enabled: false,
            vanishing_point_y: 0.15,
            far_scale: 0.3,
            near_scale: 1.0,
            class_filter: ClassFilterConfig::default(),
        }
    }
}

// ── Domain behavior ──────────────────────────────────────────────────

impl FilterConfig {
    /// Whether the master switch is on.
    #[inline]
    pub fn is_active(&self) -> bool {
        self.enabled
    }

    /// Whether consensus filtering should be applied.
    #[inline]
    pub fn consensus_active(&self) -> bool {
        self.enabled && self.consensus_enabled
    }

    /// Whether any size threshold is configured.
    pub fn has_any_size_rule(&self) -> bool {
        self.min_bbox_width_px.is_some()
            || self.max_bbox_width_px.is_some()
            || self.min_bbox_height_px.is_some()
            || self.max_bbox_height_px.is_some()
            || self.min_bbox_area_px.is_some()
            || self.max_bbox_area_px.is_some()
            || self.min_bbox_width_pct.is_some()
            || self.max_bbox_width_pct.is_some()
            || self.min_bbox_height_pct.is_some()
            || self.max_bbox_height_pct.is_some()
            || self.min_bbox_area_pct.is_some()
            || self.max_bbox_area_pct.is_some()
            || self.min_mask_area_px.is_some()
            || self.max_mask_area_px.is_some()
            || self.min_mask_area_pct.is_some()
            || self.max_mask_area_pct.is_some()
    }

    /// Position-dependent scale factor for perspective compensation.
    /// `y_norm` is the normalized vertical position of the bbox center (0=top, 1=bottom).
    #[inline]
    pub fn perspective_factor(&self, y_norm: f32) -> f32 {
        if !self.perspective_enabled {
            return 1.0;
        }
        let vp = self.vanishing_point_y.clamp(0.0, 0.99);
        let denom = 1.0 - vp;
        if denom <= 0.0 {
            return self.far_scale;
        }
        let t = (y_norm.clamp(0.0, 1.0) - vp).max(0.0) / denom;
        self.far_scale + (self.near_scale - self.far_scale) * t
    }

    /// Apply bbox size rules to pose detections.
    /// Returns the number of detections removed.
    pub fn filter_bbox_size(&self, dets: &mut Vec<Detection>, frame_w: u32, frame_h: u32) -> u64 {
        if !self.is_active() || !self.has_any_size_rule() {
            return 0;
        }
        let before = dets.len() as u64;
        let fw = frame_w as f32;
        let fh = frame_h as f32;
        let frame_area = fw * fh;

        dets.retain(|d| self.bbox_passes(&d.bbox, fw, fh, frame_area));
        before.saturating_sub(dets.len() as u64)
    }

    fn bbox_passes(&self, bbox: &BBox, fw: f32, fh: f32, frame_area: f32) -> bool {
        let w = bbox.width().max(0.0);
        let h = bbox.height().max(0.0);
        let area = bbox.area();
        let cy = bbox.center_y();
        let factor = self.perspective_factor(cy / fh);

        match self.size_unit {
            SizeUnit::Pixels => {
                if let Some(min) = self.min_bbox_width_px {
                    if w < min * factor {
                        return false;
                    }
                }
                if let Some(max) = self.max_bbox_width_px {
                    if w > max * factor {
                        return false;
                    }
                }
                if let Some(min) = self.min_bbox_height_px {
                    if h < min * factor {
                        return false;
                    }
                }
                if let Some(max) = self.max_bbox_height_px {
                    if h > max * factor {
                        return false;
                    }
                }
                if let Some(min) = self.min_bbox_area_px {
                    if area < min * factor {
                        return false;
                    }
                }
                if let Some(max) = self.max_bbox_area_px {
                    if area > max * factor {
                        return false;
                    }
                }
            }
            SizeUnit::Percentage => {
                if let Some(min) = self.min_bbox_width_pct {
                    if w < min * fw * factor {
                        return false;
                    }
                }
                if let Some(max) = self.max_bbox_width_pct {
                    if w > max * fw * factor {
                        return false;
                    }
                }
                if let Some(min) = self.min_bbox_height_pct {
                    if h < min * fh * factor {
                        return false;
                    }
                }
                if let Some(max) = self.max_bbox_height_pct {
                    if h > max * fh * factor {
                        return false;
                    }
                }
                if let Some(min) = self.min_bbox_area_pct {
                    if area < min * frame_area * factor {
                        return false;
                    }
                }
                if let Some(max) = self.max_bbox_area_pct {
                    if area > max * frame_area * factor {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Apply mask area rules to segmentation results.
    /// Returns the number of detections removed.
    pub fn filter_mask_size(
        &self,
        segs: &mut Vec<SegDetection>,
        frame_w: u32,
        frame_h: u32,
    ) -> u64 {
        if !self.is_active() {
            return 0;
        }
        let before = segs.len() as u64;
        let fw = frame_w as f32;
        let fh = frame_h as f32;
        let frame_area = fw * fh;

        segs.retain(|s| self.mask_passes(s, fh, frame_area));
        before.saturating_sub(segs.len() as u64)
    }

    fn mask_passes(&self, seg: &SegDetection, fh: f32, frame_area: f32) -> bool {
        let mask_px = seg.mask_pixels.iter().filter(|&&b| b > 0).count() as u32;
        let cy = seg.bbox.center_y();
        let factor = self.perspective_factor(cy / fh);

        match self.size_unit {
            SizeUnit::Pixels => {
                if let Some(min) = self.min_mask_area_px {
                    if mask_px < (min as f32 * factor) as u32 {
                        return false;
                    }
                }
                if let Some(max) = self.max_mask_area_px {
                    if mask_px > (max as f32 * factor) as u32 {
                        return false;
                    }
                }
            }
            SizeUnit::Percentage => {
                if let Some(min) = self.min_mask_area_pct {
                    if (mask_px as f32) < min * frame_area * factor {
                        return false;
                    }
                }
                if let Some(max) = self.max_mask_area_pct {
                    if (mask_px as f32) > max * frame_area * factor {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Apply cross-model consensus: keeps only person detections confirmed by the other model.
    /// Returns (filtered_detections, filtered_segmentations, total_removed_count).
    pub fn filter_consensus(
        &self,
        dets: &[Detection],
        segs: &[SegDetection],
    ) -> (Vec<Detection>, Vec<SegDetection>, u64) {
        if !self.consensus_active() {
            return (dets.to_vec(), segs.to_vec(), 0);
        }

        let before = (dets.len() + segs.len()) as u64;

        let filtered_dets: Vec<Detection> = dets
            .iter()
            .filter(|d| {
                if d.class_name != "person" {
                    return true;
                }
                segs.iter()
                    .filter(|s| s.class_name == "person")
                    .any(|s| d.bbox.iou(&s.bbox) >= self.consensus_iou_threshold)
            })
            .cloned()
            .collect();

        let filtered_segs: Vec<SegDetection> = segs
            .iter()
            .filter(|s| {
                if s.class_name != "person" {
                    return true;
                }
                dets.iter()
                    .filter(|d| d.class_name == "person")
                    .any(|d| d.bbox.iou(&s.bbox) >= self.consensus_iou_threshold)
            })
            .cloned()
            .collect();

        let after = (filtered_dets.len() + filtered_segs.len()) as u64;
        (filtered_dets, filtered_segs, before.saturating_sub(after))
    }

    /// Apply per-class max-count and overlap rules to segmentation detections.
    /// Returns the number of detections removed.
    pub fn filter_by_class(&self, segs: &mut Vec<SegDetection>) -> u64 {
        if !self.is_active() || !self.class_filter.enabled || self.class_filter.rules.is_empty() {
            return 0;
        }
        let before = segs.len() as u64;
        for rule in &self.class_filter.rules {
            rule.apply(segs);
        }
        before.saturating_sub(segs.len() as u64)
    }
}

// ── Geometric helpers ────────────────────────────────────────────────

use crate::BBox;

/// Generic NMS: sort by the given comparator, keep highest-ranked, suppress overlapping.
fn class_nms(
    segs: &[SegDetection],
    indices: &[usize],
    iou_threshold: f32,
    sort_by: impl Fn(&SegDetection, &SegDetection) -> std::cmp::Ordering,
) -> Vec<usize> {
    if indices.len() <= 1 {
        return indices.to_vec();
    }
    let mut sorted: Vec<usize> = indices.to_vec();
    sorted.sort_by(|&a, &b| sort_by(&segs[a], &segs[b]));

    let mut kept: Vec<usize> = Vec::with_capacity(sorted.len());
    for &i in &sorted {
        let bbox = &segs[i].bbox;
        if !kept.iter().any(|&k| segs[k].bbox.iou(bbox) > iou_threshold) {
            kept.push(i);
        }
    }
    kept
}

/// Remove detections whose bbox is fully contained inside another (priority: larger area).
fn class_no_containment(segs: &[SegDetection], indices: &[usize]) -> Vec<usize> {
    if indices.len() <= 1 {
        return indices.to_vec();
    }
    let mut sorted: Vec<usize> = indices.to_vec();
    sorted.sort_by(|&a, &b| {
        segs[b]
            .bbox
            .area()
            .partial_cmp(&segs[a].bbox.area())
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut kept: Vec<usize> = Vec::with_capacity(sorted.len());
    for &i in &sorted {
        let bbox = &segs[i].bbox;
        if !kept.iter().any(|&k| segs[k].bbox.contains(bbox)) {
            kept.push(i);
        }
    }
    kept
}
