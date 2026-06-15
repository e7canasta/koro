use robo_contracts::{Detection2D, DetectionId, ImagePoint, ImageRect, Keypoint2D};
use robo_core::Detection;

pub trait DetectionSource: Send {
    fn detect(&self, frame_id: u64, width: u32, height: u32) -> Vec<Detection2D>;
}

pub struct FakeDetectionSource;

impl FakeDetectionSource {
    pub fn new() -> Self {
        Self
    }
}

impl DetectionSource for FakeDetectionSource {
    fn detect(&self, frame_id: u64, _width: u32, _height: u32) -> Vec<Detection2D> {
        let phase1 = (frame_id as f32 * 0.02).sin();
        let phase2 = (frame_id as f32 * 0.025 + 1.5).sin();
        let phase3 = (frame_id as f32 * 0.015 + 3.0).sin();

        vec![
            Detection2D {
                id: DetectionId::new(),
                class_label: "person".into(),
                confidence: 0.88 + phase1 * 0.07,
                bbox: ImageRect {
                    min: ImagePoint {
                        x: 0.10 + phase1 * 0.05,
                        y: 0.08,
                    },
                    max: ImagePoint {
                        x: 0.35 + phase1 * 0.05,
                        y: 0.55,
                    },
                },
                keypoints: vec![],
            },
            Detection2D {
                id: DetectionId::new(),
                class_label: "car".into(),
                confidence: 0.75 + phase2 * 0.10,
                bbox: ImageRect {
                    min: ImagePoint {
                        x: 0.40 + phase2 * 0.08,
                        y: 0.30,
                    },
                    max: ImagePoint {
                        x: 0.75 + phase2 * 0.08,
                        y: 0.70,
                    },
                },
                keypoints: vec![],
            },
            Detection2D {
                id: DetectionId::new(),
                class_label: "bicycle".into(),
                confidence: 0.60 + phase3 * 0.15,
                bbox: ImageRect {
                    min: ImagePoint {
                        x: 0.65 + phase3 * 0.10,
                        y: 0.50,
                    },
                    max: ImagePoint {
                        x: 0.85 + phase3 * 0.10,
                        y: 0.80,
                    },
                },
                keypoints: vec![],
            },
        ]
    }
}

pub fn detection_to_2d(detection: &Detection, width: u32, height: u32) -> Detection2D {
    let w = width as f32;
    let h = height as f32;

    let keypoints: Vec<Keypoint2D> = detection
        .keypoints
        .iter()
        .map(|(coco_kp, kp)| Keypoint2D {
            label: coco_kp.name().to_string(),
            point: ImagePoint {
                x: kp.x / w,
                y: kp.y / h,
            },
            confidence: kp.confidence,
        })
        .collect();

    Detection2D {
        id: DetectionId::new(),
        class_label: detection.class_name.clone(),
        confidence: detection.confidence,
        bbox: ImageRect {
            min: ImagePoint {
                x: detection.bbox.x1 / w,
                y: detection.bbox.y1 / h,
            },
            max: ImagePoint {
                x: detection.bbox.x2 / w,
                y: detection.bbox.y2 / h,
            },
        },
        keypoints,
    }
}

pub fn detections_to_2d(detections: &[Detection], width: u32, height: u32) -> Vec<Detection2D> {
    detections
        .iter()
        .map(|d| detection_to_2d(d, width, height))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use robo_core::{BBox, CocoKeypoint, Detection, Keypoint};

    use super::*;

    fn make_detection(x1: f32, y1: f32, x2: f32, y2: f32) -> Detection {
        Detection {
            bbox: BBox::new(x1, y1, x2, y2),
            confidence: 0.9,
            class_id: 0,
            class_name: "person".into(),
            keypoints: HashMap::new(),
            posture: None,
        }
    }

    fn make_detection_with_keypoints(x1: f32, y1: f32, x2: f32, y2: f32) -> Detection {
        let mut keypoints = HashMap::new();
        keypoints.insert(
            CocoKeypoint::Nose,
            Keypoint {
                x: 50.0,
                y: 20.0,
                confidence: 0.95,
            },
        );
        keypoints.insert(
            CocoKeypoint::LeftShoulder,
            Keypoint {
                x: 40.0,
                y: 50.0,
                confidence: 0.8,
            },
        );
        Detection {
            bbox: BBox::new(x1, y1, x2, y2),
            confidence: 0.9,
            class_id: 0,
            class_name: "person".into(),
            keypoints,
            posture: None,
        }
    }

    #[test]
    fn detection_to_2d_bbox_normalized() {
        let det = make_detection(100.0, 50.0, 200.0, 150.0);
        let d2d = detection_to_2d(&det, 400, 300);

        assert_eq!(d2d.class_label, "person");
        assert!((d2d.confidence - 0.9).abs() < 0.001);
        assert!((d2d.bbox.min.x - 0.25).abs() < 0.001);
        assert!((d2d.bbox.min.y - 0.16666).abs() < 0.01);
        assert!((d2d.bbox.max.x - 0.5).abs() < 0.001);
        assert!((d2d.bbox.max.y - 0.5).abs() < 0.001);
        assert!(d2d.keypoints.is_empty());
    }

    #[test]
    fn detection_to_2d_keypoints_normalized() {
        let det = make_detection_with_keypoints(0.0, 0.0, 200.0, 100.0);
        let d2d = detection_to_2d(&det, 200, 100);

        assert_eq!(d2d.keypoints.len(), 2);
        let nose = d2d.keypoints.iter().find(|k| k.label == "nose").unwrap();
        assert!((nose.point.x - 0.25).abs() < 0.001);
        assert!((nose.point.y - 0.2).abs() < 0.001);
        assert!((nose.confidence - 0.95).abs() < 0.001);
    }

    #[test]
    fn detections_to_2d_multiple() {
        let dets = vec![
            make_detection(0.0, 0.0, 50.0, 50.0),
            make_detection(50.0, 50.0, 100.0, 100.0),
        ];
        let d2d_list = detections_to_2d(&dets, 100, 100);
        assert_eq!(d2d_list.len(), 2);
        assert!((d2d_list[0].bbox.max.x - 0.5).abs() < 0.001);
        assert!((d2d_list[1].bbox.min.x - 0.5).abs() < 0.001);
    }

    #[test]
    fn fake_detection_source_returns_detections() {
        let source = FakeDetectionSource::new();
        let dets = source.detect(1, 640, 480);
        assert!(!dets.is_empty());
        assert!(dets.iter().any(|d| d.class_label == "person"));
        assert!(dets.iter().any(|d| d.class_label == "car"));
        assert!(dets.iter().any(|d| d.class_label == "bicycle"));
    }
}
