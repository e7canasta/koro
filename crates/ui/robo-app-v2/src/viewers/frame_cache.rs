use std::sync::Arc;

use gpui::{RenderImage, Window};

pub(crate) struct FrameCache {
    current: Option<Arc<RenderImage>>,
    previous: Option<Arc<RenderImage>>,
}

impl FrameCache {
    pub fn new() -> Self {
        Self {
            current: None,
            previous: None,
        }
    }

    pub fn swap(&mut self, new_frame: Arc<RenderImage>, window: &mut Window) {
        if let Some(current) = self.current.take() {
            if let Some(prev) = self.previous.take() {
                if prev.id != current.id {
                    let _ = window.drop_image(prev);
                }
            }
            self.previous = Some(current);
        }
        self.current = Some(new_frame);
    }

    pub fn drop_all(&mut self, window: &mut Window) {
        if let Some(frame) = self.previous.take() {
            let _ = window.drop_image(frame);
        }
        if let Some(frame) = self.current.take() {
            let _ = window.drop_image(frame);
        }
    }
}
