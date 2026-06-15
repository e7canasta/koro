use std::sync::Arc;
use std::time::Instant;

use gpui::RenderImage;
use image::{Frame, RgbaImage};
use robo_session::StreamPresenter;
use smallvec::SmallVec;

pub(crate) struct GpuiRenderImagePresenter;

impl StreamPresenter for GpuiRenderImagePresenter {
    type Output = Arc<RenderImage>;

    fn present_bgra(&self, frame: Arc<RgbaImage>) -> (Arc<RenderImage>, f32) {
        let started = Instant::now();
        let image = Arc::try_unwrap(frame).unwrap_or_else(|frame| (*frame).clone());
        let render_image = Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(image), 1)));
        let elapsed_ms = started.elapsed().as_secs_f32() * 1000.0;
        (render_image, elapsed_ms)
    }
}
