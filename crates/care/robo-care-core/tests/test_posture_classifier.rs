use robo_care_core::PostureClassifier;
use robo_care_core::agents::TorsoAngleClassifier;
use robo_care_core::types::PostureClass;

/// Build a keypoints vec with 17 COCO slots. Defaults all to (0,0,0).
fn kps(entries: &[(usize, f32, f32, f32)]) -> Vec<(f32, f32, f32)> {
    let mut v = vec![(0.0, 0.0, 0.0); 17];
    for &(idx, x, y, c) in entries {
        v[idx] = (x, y, c);
    }
    v
}

// Indices: 5=LShoulder, 6=RShoulder, 11=LHip, 12=RHip, 13=LKnee, 14=RKnee, 15=LAnkle, 16=RAnkle

#[test]
fn horizontal_when_flat_on_ground() {
    let classifier = TorsoAngleClassifier::new();
    // Person lying down: hips, knees, ankles have very small y-spread
    let kps = kps(&[
        (5, 0.3, 0.40, 1.0),  // L shoulder
        (6, 0.7, 0.40, 1.0),  // R shoulder
        (11, 0.3, 0.48, 1.0), // L hip
        (12, 0.7, 0.48, 1.0), // R hip
        (13, 0.3, 0.50, 1.0), // L knee
        (14, 0.7, 0.50, 1.0), // R knee
        (15, 0.3, 0.52, 1.0), // L ankle
        (16, 0.7, 0.52, 1.0), // R ankle
    ]);
    assert_eq!(classifier.classify(&kps), PostureClass::Horizontal);
}

#[test]
fn standing_when_tall() {
    let classifier = TorsoAngleClassifier::new();
    // Standing: large y-spread between hips and ankles
    let kps = kps(&[
        (5, 0.4, 0.20, 1.0),  // L shoulder
        (6, 0.6, 0.20, 1.0),  // R shoulder
        (11, 0.4, 0.45, 1.0), // L hip
        (12, 0.6, 0.45, 1.0), // R hip
        (13, 0.4, 0.65, 1.0), // L knee
        (14, 0.6, 0.65, 1.0), // R knee
        (15, 0.4, 0.85, 1.0), // L ankle
        (16, 0.6, 0.85, 1.0), // R ankle
    ]);
    assert_eq!(classifier.classify(&kps), PostureClass::Standing);
}

#[test]
fn sitting_when_knees_near_hips() {
    let classifier = TorsoAngleClassifier::new();
    // Sitting: knee near hip vertically, torso present
    // Include ankles at slightly below knee to push y_spread above horizontal threshold
    let kps = kps(&[
        (5, 0.4, 0.30, 1.0),  // L shoulder
        (6, 0.6, 0.30, 1.0),  // R shoulder
        (11, 0.4, 0.60, 1.0), // L hip
        (12, 0.6, 0.60, 1.0), // R hip
        (13, 0.4, 0.64, 1.0), // L knee (close to hip)
        (14, 0.6, 0.64, 1.0), // R knee
        (15, 0.4, 0.72, 1.0), // L ankle (adds y-spread to avoid horizontal)
        (16, 0.6, 0.72, 1.0), // R ankle
    ]);
    assert_eq!(classifier.classify(&kps), PostureClass::Sitting);
}

#[test]
fn unknown_with_few_keypoints() {
    let classifier = TorsoAngleClassifier::new();
    let kps = kps(&[(0, 0.5, 0.5, 1.0)]);
    assert_eq!(classifier.classify(&kps), PostureClass::Unknown);
}

#[test]
fn ignores_low_confidence_keypoints() {
    let classifier = TorsoAngleClassifier::new();
    let kps = kps(&[
        (5, 0.4, 0.45, 0.3), // low confidence
        (6, 0.6, 0.45, 0.3),
        (11, 0.4, 0.45, 0.3),
        (12, 0.6, 0.45, 0.3),
    ]);
    assert_eq!(classifier.classify(&kps), PostureClass::Unknown);
}

#[test]
fn zero_keypoints_is_unknown() {
    let classifier = TorsoAngleClassifier::new();
    assert_eq!(classifier.classify(&[]), PostureClass::Unknown);
}

#[test]
fn all_low_confidence_is_unknown() {
    let classifier = TorsoAngleClassifier::new();
    let kps = kps(&[
        (5, 0.5, 0.5, 0.2),
        (6, 0.6, 0.5, 0.2),
        (11, 0.5, 0.6, 0.2),
        (12, 0.6, 0.6, 0.2),
        (13, 0.5, 0.7, 0.2),
    ]);
    assert_eq!(classifier.classify(&kps), PostureClass::Unknown);
}

#[test]
fn torso_only_with_enough_spread_is_standing() {
    let classifier = TorsoAngleClassifier::new();
    // Just shoulders and hips, vertical spread > 0.04
    let kps = kps(&[
        (5, 0.45, 0.20, 1.0),
        (6, 0.55, 0.20, 1.0),
        (11, 0.45, 0.30, 1.0),
        (12, 0.55, 0.30, 1.0),
    ]);
    assert_eq!(classifier.classify(&kps), PostureClass::Standing);
}
