use crate::traits::posture::PostureClassifier;
use crate::types::PostureClass;

/// Port of robo-onnx/src/posture.rs + care_core/posture.py
/// Uses COCO keypoint indices: 5,6=shoulders, 11,12=hips, 13,14=knees, 15,16=ankles
#[derive(Debug)]
pub struct TorsoAngleClassifier {
    horizontal_threshold: f32,
    sitting_threshold: f32,
    min_visible: usize,
}

impl TorsoAngleClassifier {
    pub fn new() -> Self {
        Self {
            horizontal_threshold: 0.08,
            sitting_threshold: 0.10,
            min_visible: 3,
        }
    }
}

impl Default for TorsoAngleClassifier {
    fn default() -> Self {
        Self::new()
    }
}

impl PostureClassifier for TorsoAngleClassifier {
    fn classify(&self, keypoints: &[(f32, f32, f32)]) -> PostureClass {
        let _n = keypoints.len();

        let visible_count = keypoints.iter().filter(|k| k.2 > 0.5).count();
        if visible_count < self.min_visible {
            return PostureClass::Unknown;
        }

        let get = |i: usize| -> Option<(f32, f32)> {
            keypoints.get(i).filter(|k| k.2 > 0.5).map(|k| (k.0, k.1))
        };

        let l_shoulder = get(5);
        let r_shoulder = get(6);
        let l_hip = get(11);
        let r_hip = get(12);
        let l_knee = get(13);
        let r_knee = get(14);
        let l_ankle = get(15);
        let r_ankle = get(16);

        let has_hips = l_hip.is_some() || r_hip.is_some();
        let has_lower_body =
            l_knee.is_some() || r_knee.is_some() || l_ankle.is_some() || r_ankle.is_some();
        let has_torso = l_shoulder.is_some() || r_shoulder.is_some();

        let shp_y = {
            let mut ys = Vec::new();
            if let Some(s) = l_shoulder {
                ys.push(s.1);
            }
            if let Some(s) = r_shoulder {
                ys.push(s.1);
            }
            if ys.is_empty() {
                None
            } else {
                Some(ys.iter().sum::<f32>() / ys.len() as f32)
            }
        };

        let hip_y = {
            let mut ys = Vec::new();
            if let Some(h) = l_hip {
                ys.push(h.1);
            }
            if let Some(h) = r_hip {
                ys.push(h.1);
            }
            if ys.is_empty() {
                None
            } else {
                Some(ys.iter().sum::<f32>() / ys.len() as f32)
            }
        };

        let knee_y = {
            let mut ys = Vec::new();
            if let Some(k) = l_knee {
                ys.push(k.1);
            }
            if let Some(k) = r_knee {
                ys.push(k.1);
            }
            if ys.is_empty() {
                None
            } else {
                Some(ys.iter().sum::<f32>() / ys.len() as f32)
            }
        };

        let ankle_y = {
            let mut ys = Vec::new();
            if let Some(a) = l_ankle {
                ys.push(a.1);
            }
            if let Some(a) = r_ankle {
                ys.push(a.1);
            }
            if ys.is_empty() {
                None
            } else {
                Some(ys.iter().sum::<f32>() / ys.len() as f32)
            }
        };

        // Horizontal check: low y-spread among hip, knee, ankle
        if has_hips && has_lower_body {
            let mut y_vals: Vec<f32> = Vec::new();
            if let Some(y) = hip_y {
                y_vals.push(y);
            }
            if let Some(y) = knee_y {
                y_vals.push(y);
            }
            if let Some(y) = ankle_y {
                y_vals.push(y);
            }

            if y_vals.len() >= 2 {
                let y_min = y_vals.iter().cloned().fold(f32::MAX, f32::min);
                let y_max = y_vals.iter().cloned().fold(f32::MIN, f32::max);
                let y_spread = (y_max - y_min).abs();

                if y_spread < self.horizontal_threshold {
                    return PostureClass::Horizontal;
                }
            }
        }

        // Sitting check: knee near hip vertically
        if has_hips && has_lower_body {
            if let Some(knee_y_val) = knee_y {
                if let Some(hip_y_val) = hip_y {
                    let knee_hip_dist = (knee_y_val - hip_y_val).abs();
                    if knee_hip_dist < self.sitting_threshold && has_torso {
                        if let Some(shp_y_val) = shp_y {
                            if (hip_y_val - shp_y_val).abs() > 0.03 {
                                return PostureClass::Sitting;
                            }
                        }
                    }
                }
            }
        }

        // Standing check
        if has_hips && has_lower_body {
            // Compute body_axis_ratio from keypoints
            let all_visible: Vec<&(f32, f32, f32)> =
                keypoints.iter().filter(|k| k.2 > 0.5).collect();
            if all_visible.len() >= 3 {
                let x_min = all_visible.iter().map(|k| k.0).fold(f32::MAX, f32::min);
                let x_max = all_visible.iter().map(|k| k.0).fold(f32::MIN, f32::max);
                let y_min = all_visible.iter().map(|k| k.1).fold(f32::MAX, f32::min);
                let y_max = all_visible.iter().map(|k| k.1).fold(f32::MIN, f32::max);
                let x_range = x_max - x_min;
                let body_axis = if x_range > 0.001 {
                    (y_max - y_min) / x_range
                } else {
                    10.0
                };

                let leg_vertical = body_axis > 0.05;
                let torso_vertical = has_torso
                    && hip_y
                        .zip(shp_y)
                        .map_or(false, |(h, s)| (h - s).abs() > 0.03);
                if leg_vertical || torso_vertical {
                    return PostureClass::Standing;
                }
            }
        }

        if has_torso
            && hip_y
                .zip(shp_y)
                .map_or(false, |(h, s)| (h - s).abs() > 0.04)
        {
            return PostureClass::Standing;
        }

        PostureClass::Unknown
    }
}
