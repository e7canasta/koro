use crate::types::PostureClass;

pub trait PostureClassifier: Send + Sync + std::fmt::Debug {
    fn classify(&self, keypoints: &[(f32, f32, f32)]) -> PostureClass;
}
