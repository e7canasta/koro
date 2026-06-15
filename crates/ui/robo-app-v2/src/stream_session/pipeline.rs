use std::sync::Arc;

use gpui::RenderImage;
use robo_session::Pipeline;

use crate::config::EngineConfig;

pub(crate) fn make_pipeline(config: &EngineConfig) -> Pipeline<Arc<RenderImage>> {
    Pipeline::new(config, Box::new(super::presenter::GpuiRenderImagePresenter))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbaImage;
    use robo_contracts::Detection2D;
    use robo_session::{FrameContext, PipelineStage};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Instant;

    fn make_test_frame(w: u32, h: u32) -> Arc<RgbaImage> {
        Arc::new(RgbaImage::new(w, h))
    }

    #[test]
    fn pipeline_output_has_correct_frame_size() {
        let config = EngineConfig::default();
        let mut pipeline = make_pipeline(&config);

        let frame = make_test_frame(640, 480);
        let output = pipeline.process_frame(frame, 640, 480, 1, Vec::new(), Instant::now());

        assert_eq!(output.frame_size, (640, 480));
        assert!(output.render_image.is_some());
        assert!(output.render_image_build_ms.is_some());
    }

    #[test]
    fn pipeline_accepts_custom_stage() {
        static STAGE_RAN: AtomicBool = AtomicBool::new(false);

        struct TestStage;
        impl PipelineStage for TestStage {
            fn name(&self) -> &'static str {
                "test"
            }
            fn process(&mut self, _ctx: &mut FrameContext) -> bool {
                STAGE_RAN.store(true, Ordering::SeqCst);
                true
            }
        }

        let config = EngineConfig::default();
        let mut pipeline = make_pipeline(&config);
        pipeline.add_stage(Box::new(TestStage));

        let frame = make_test_frame(100, 100);
        pipeline.process_frame(frame, 100, 100, 1, Vec::new(), Instant::now());

        assert!(STAGE_RAN.load(Ordering::SeqCst));
    }

    #[test]
    fn pipeline_stage_can_stop_chain() {
        struct StopStage;
        impl PipelineStage for StopStage {
            fn name(&self) -> &'static str {
                "stop"
            }
            fn process(&mut self, _ctx: &mut FrameContext) -> bool {
                false
            }
        }

        static SECOND_STAGE_RAN: AtomicBool = AtomicBool::new(false);

        struct SecondStage;
        impl PipelineStage for SecondStage {
            fn name(&self) -> &'static str {
                "second"
            }
            fn process(&mut self, _ctx: &mut FrameContext) -> bool {
                SECOND_STAGE_RAN.store(true, Ordering::SeqCst);
                true
            }
        }

        let config = EngineConfig::default();
        let mut pipeline = make_pipeline(&config);
        pipeline.add_stage(Box::new(StopStage));
        pipeline.add_stage(Box::new(SecondStage));

        let frame = make_test_frame(100, 100);
        pipeline.process_frame(frame, 100, 100, 1, Vec::new(), Instant::now());

        assert!(!SECOND_STAGE_RAN.load(Ordering::SeqCst));
    }

    #[test]
    fn stage_receives_context() {
        use std::sync::Mutex;

        let last_detections: Arc<Mutex<Vec<Detection2D>>> = Arc::new(Mutex::new(Vec::new()));

        struct ContextCheckStage {
            detections_out: Arc<Mutex<Vec<Detection2D>>>,
        }
        impl PipelineStage for ContextCheckStage {
            fn name(&self) -> &'static str {
                "context_check"
            }
            fn process(&mut self, ctx: &mut FrameContext) -> bool {
                *self.detections_out.lock().unwrap() = ctx.detections.clone();
                true
            }
        }

        let config = EngineConfig::default();
        let mut pipeline = make_pipeline(&config);

        let stage = ContextCheckStage {
            detections_out: last_detections.clone(),
        };
        pipeline.add_stage(Box::new(stage));

        let det = Detection2D {
            id: robo_contracts::DetectionId::new(),
            class_label: "person".into(),
            confidence: 0.95,
            bbox: robo_contracts::ImageRect {
                min: robo_contracts::ImagePoint { x: 0.1, y: 0.1 },
                max: robo_contracts::ImagePoint { x: 0.5, y: 0.5 },
            },
            keypoints: Vec::new(),
        };

        let frame = make_test_frame(100, 100);
        pipeline.process_frame(frame, 100, 100, 1, vec![det], Instant::now());

        let captured = last_detections.lock().unwrap();
        assert_eq!(captured.len(), 1);
        assert_eq!(captured[0].class_label, "person");
        assert!((captured[0].confidence - 0.95).abs() < 0.001);
    }
}
