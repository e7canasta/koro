use std::collections::HashMap;

use robo_contracts::{Detection2D, DetectionId, ImagePoint, ImageRect, Keypoint2D};
use robo_core::{BBox, CocoKeypoint, Detection, Keypoint, PostureClass, PostureResult};
use ultralytics_inference::{Boxes as UltraBoxes, Keypoints as UltraKeypoints, Results as UltraResults};

pub fn yolo_results_to_robo_detections(results: &UltraResults, img_w: u32, img_h: u32) -> Vec<Detection> {
    let mut detections = Vec::new();

    if let Some(ref boxes) = results.boxes {
        let xyxy = boxes.xyxy();
        let conf = boxes.conf();
        let cls = boxes.cls();
        let n = boxes.len();

        let keypoints: Vec<HashMap<CocoKeypoint, Keypoint>> = if let Some(ref kps) = results.keypoints {
            extract_keypoints_per_detection(kps, n, img_w, img_h)
        } else {
            vec![HashMap::new(); n]
        };

        for i in 0..n {
            let class_id = cls[i] as usize;
            let class_name = results
                .names
                .get(&class_id)
                .cloned()
                .unwrap_or_else(|| format!("class_{class_id}"));

            let bbox = BBox::new(xyxy[[i, 0]], xyxy[[i, 1]], xyxy[[i, 2]], xyxy[[i, 3]]);

            let kps = keypoints.get(i).cloned().unwrap_or_default();

            let posture = if !kps.is_empty() {
                Some(classify_posture_from_keypoints(&kps, 0.08, 0.10, 3))
            } else {
                None
            };

            detections.push(Detection {
                bbox,
                confidence: conf[i],
                class_id,
                class_name,
                keypoints: kps,
                posture,
            });
        }
    }

    detections
}

fn extract_keypoints_per_detection(
    kps: &UltraKeypoints,
    num_detections: usize,
    img_w: u32,
    img_h: u32,
) -> Vec<HashMap<CocoKeypoint, Keypoint>> {
    let mut result = vec![HashMap::new(); num_detections];

    let data = &kps.data;
    let n = data.shape()[0];
    let k = data.shape()[1];
    let has_conf = data.shape()[2] == 3;

    let coco_order: [CocoKeypoint; 17] = CocoKeypoint::ALL;
    let max_kp = k.min(17);

    for i in 0..n.min(num_detections) {
        let mut kp_map = HashMap::new();
        for j in 0..max_kp {
            let x = data[[i, j, 0]];
            let y = data[[i, j, 1]];
            let conf = if has_conf { data[[i, j, 2]] } else { 1.0 };

            if conf > 0.0 {
                kp_map.insert(
                    coco_order[j],
                    Keypoint {
                        x: x.clamp(0.0, img_w as f32) / img_w.max(1) as f32,
                        y: y.clamp(0.0, img_h as f32) / img_h.max(1) as f32,
                        confidence: conf,
                    },
                );
            }
        }
        result[i] = kp_map;
    }

    result
}

pub fn robo_detections_to_contract_detections(
    detections: &[Detection],
    img_w: u32,
    img_h: u32,
) -> Vec<Detection2D> {
    let w = img_w as f32;
    let h = img_h as f32;

    detections
        .iter()
        .map(|d| {
            let keypoints: Vec<Keypoint2D> = d
                .keypoints
                .iter()
                .map(|(coco_kp, kp)| Keypoint2D {
                    label: coco_kp.name().to_string(),
                    point: ImagePoint {
                        x: kp.x,
                        y: kp.y,
                    },
                    confidence: kp.confidence,
                })
                .collect();

            Detection2D {
                id: DetectionId::new(),
                class_label: d.class_name.clone(),
                confidence: d.confidence,
                bbox: ImageRect {
                    min: ImagePoint {
                        x: (d.bbox.x1 / w).clamp(0.0, 1.0),
                        y: (d.bbox.y1 / h).clamp(0.0, 1.0),
                    },
                    max: ImagePoint {
                        x: (d.bbox.x2 / w).clamp(0.0, 1.0),
                        y: (d.bbox.y2 / h).clamp(0.0, 1.0),
                    },
                },
                keypoints,
            }
        })
        .collect()
}

fn keypoint_center(
    keypoints: &HashMap<CocoKeypoint, Keypoint>,
    left_name: CocoKeypoint,
    right_name: CocoKeypoint,
) -> (f32, f32, f32) {
    let l = keypoints
        .get(&left_name)
        .map(|k| (k.x, k.y, k.confidence))
        .unwrap_or((0.0, 0.0, 0.0));
    let r = keypoints
        .get(&right_name)
        .map(|k| (k.x, k.y, k.confidence))
        .unwrap_or((0.0, 0.0, 0.0));
    let avg_conf = (l.2 + r.2) / 2.0;
    if l.2 <= 0.0 && r.2 <= 0.0 {
        return (0.0, 0.0, 0.0);
    }
    if l.2 <= 0.0 {
        return (r.0, r.1, r.2);
    }
    if r.2 <= 0.0 {
        return (l.0, l.1, l.2);
    }
    ((l.0 + r.0) / 2.0, (l.1 + r.1) / 2.0, avg_conf)
}

fn visible_count(keypoints: &HashMap<CocoKeypoint, Keypoint>) -> usize {
    keypoints.values().filter(|k| k.confidence > 0.0).count()
}

fn compute_torso_angle(shoulders: (f32, f32, f32), hips: (f32, f32, f32)) -> Option<f32> {
    if shoulders.2 <= 0.0 || hips.2 <= 0.0 {
        return None;
    }
    let dx = hips.0 - shoulders.0;
    let dy = hips.1 - shoulders.1;
    let hypot = (dx * dx + dy * dy).sqrt();
    if hypot < 1e-6 {
        return None;
    }
    let angle_rad = dx.atan2(dy);
    Some(angle_rad.to_degrees())
}

fn classify_posture_from_keypoints(
    keypoints: &HashMap<CocoKeypoint, Keypoint>,
    horizontal_threshold: f32,
    sitting_threshold: f32,
    min_visible: usize,
) -> PostureResult {
    let visible = visible_count(keypoints);
    if visible < min_visible {
        return PostureResult::unknown();
    }

    let shp = keypoint_center(
        keypoints,
        CocoKeypoint::LeftShoulder,
        CocoKeypoint::RightShoulder,
    );
    let hip = keypoint_center(keypoints, CocoKeypoint::LeftHip, CocoKeypoint::RightHip);
    let knee = keypoint_center(keypoints, CocoKeypoint::LeftKnee, CocoKeypoint::RightKnee);
    let ankle = keypoint_center(keypoints, CocoKeypoint::LeftAnkle, CocoKeypoint::RightAnkle);

    let (shp_y, shp_c) = (shp.1, shp.2);
    let (hip_y, hip_c) = (hip.1, hip.2);
    let (knee_y, knee_c) = (knee.1, knee.2);
    let (ankle_y, ankle_c) = (ankle.1, ankle.2);

    let body_axis = if ankle_c > 0.0 && hip_c > 0.0 {
        (hip_y - ankle_y).abs()
    } else {
        0.0
    };

    let has_lower_body = knee_c > 0.0 || ankle_c > 0.0;
    let has_torso = shp_c > 0.0 && hip_c > 0.0;
    let has_hips = hip_c > 0.0;

    if has_hips && has_lower_body {
        let mut y_points = Vec::new();
        for (y, c) in [(hip_y, hip_c), (knee_y, knee_c), (ankle_y, ankle_c)] {
            if c > 0.0 {
                y_points.push(y);
            }
        }
        if y_points.len() >= 2 {
            let y_min = y_points.iter().cloned().fold(f32::MAX, f32::min);
            let y_max = y_points.iter().cloned().fold(f32::MIN, f32::max);
            let y_spread = (y_max - y_min).abs();

            if y_spread < horizontal_threshold {
                let confidence = (0.6_f32 + 0.35_f32 * (1.0_f32 - y_spread / horizontal_threshold))
                    .min(0.95_f32);
                let angle = compute_torso_angle(shp, hip);
                return PostureResult {
                    posture: PostureClass::Horizontal,
                    confidence: (confidence * 1000.0_f32).round() / 1000.0_f32,
                    torso_angle_deg: angle,
                    body_axis_ratio: (body_axis * 10000.0).round() / 10000.0,
                };
            }
        }
    }

    if has_hips && has_lower_body {
        let knee_hip_dist = if knee_c > 0.0 {
            (knee_y - hip_y).abs()
        } else {
            0.0
        };

        if knee_c > 0.0 && knee_hip_dist < sitting_threshold && has_torso {
            let torso_height = (hip_y - shp_y).abs();
            if torso_height > 0.03_f32 {
                let angle = compute_torso_angle(shp, hip);
                return PostureResult {
                    posture: PostureClass::Sitting,
                    confidence: (0.55_f32
                        + 0.35_f32 * (1.0_f32 - knee_hip_dist / sitting_threshold))
                        .min(0.90_f32),
                    torso_angle_deg: angle,
                    body_axis_ratio: (body_axis * 10000.0_f32).round() / 10000.0_f32,
                };
            }
        }
    }

    if has_hips && has_lower_body {
        let leg_vertical = body_axis > 0.05_f32;
        let torso_vertical = has_torso && (hip_y - shp_y).abs() > 0.03_f32;
        if leg_vertical || torso_vertical {
            let confidence = if leg_vertical && torso_vertical {
                0.88_f32
            } else {
                0.70_f32
            };
            let angle = compute_torso_angle(shp, hip);
            return PostureResult {
                posture: PostureClass::Standing,
                confidence: (confidence * 1000.0_f32).round() / 1000.0_f32,
                torso_angle_deg: angle,
                body_axis_ratio: (body_axis * 10000.0_f32).round() / 10000.0_f32,
            };
        }
    }

    if has_torso && (hip_y - shp_y).abs() > 0.04_f32 {
        return PostureResult {
            posture: PostureClass::Standing,
            confidence: 0.55_f32,
            torso_angle_deg: compute_torso_angle(shp, hip),
            body_axis_ratio: (body_axis * 10000.0_f32).round() / 10000.0_f32,
        };
    }

    PostureResult::unknown()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ndarray;
    use std::sync::Arc;

    #[test]
    fn empty_boxes_yields_empty_detections() {
        let results = UltraResults::new(
            ndarray::Array3::zeros((2, 2, 3)),
            String::new(),
            Arc::new(HashMap::new()),
            Default::default(),
            (2, 2),
        );
        let dets = yolo_results_to_robo_detections(&results, 640, 480);
        assert!(dets.is_empty());
    }

    #[test]
    fn boxes_without_keypoints_convert() {
        let mut names = HashMap::new();
        names.insert(0, "person".to_string());

        let data = ndarray::array![[10.0f32, 20.0, 100.0, 200.0, 0.95, 0.0]];
        let mut results = UltraResults::new(
            ndarray::Array3::zeros((2, 2, 3)),
            String::new(),
            Arc::new(names),
            Default::default(),
            (2, 2),
        );
        results.boxes = Some(UltraBoxes::new(data, (480, 640)));

        let dets = yolo_results_to_robo_detections(&results, 640, 480);
        assert_eq!(dets.len(), 1);
        assert_eq!(dets[0].class_name, "person");
        assert!((dets[0].confidence - 0.95).abs() < 0.001);
        assert!(dets[0].keypoints.is_empty());
    }

    #[test]
    fn contract_detections_normalize_coordinates() {
        let det = Detection {
            bbox: BBox::new(0.0, 0.0, 320.0, 240.0),
            confidence: 0.9,
            class_id: 0,
            class_name: "car".into(),
            keypoints: HashMap::new(),
            posture: None,
        };

        let contract_dets = robo_detections_to_contract_detections(&[det], 640, 480);
        let d = &contract_dets[0];
        assert!((d.bbox.max.x - 0.5).abs() < 0.001);
        assert!((d.bbox.max.y - 0.5).abs() < 0.001);
    }
}
