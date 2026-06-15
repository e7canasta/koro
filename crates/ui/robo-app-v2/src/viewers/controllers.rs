use gpui::Context;

use crate::viewers::Viewer;

// ── Shared fade state ──────────────────────────
// Extracted after the 4th controller duplicated the same 5 fields.
// Docs: memoria-bounded-contexts.md §6 "Deuda técnica conocida"

pub(crate) struct FadeState {
    pub opacity: f32,
    target_opacity: f32,
    fade_running: bool,
    fade_ms: u64,
}

impl FadeState {
    fn new(fade_ms: u64) -> Self {
        Self {
            opacity: 0.0,
            target_opacity: 0.0,
            fade_running: false,
            fade_ms,
        }
    }

    fn prepare_toggle(&mut self, show: bool) {
        self.target_opacity = if show { 1.0 } else { 0.0 };
    }
}

macro_rules! fade_start {
    ($cx:expr, $state:expr, $field:ident, $step_ms:expr, $smooth:expr) => {{
        if $state.fade_running {
            return;
        }
        $state.fade_running = true;
        let target = $state.target_opacity;
        let step_ms: u64 = $step_ms;
        let smooth: f32 = $smooth;
        $cx.spawn(
            async move |this: gpui::WeakEntity<Viewer>, cx: &mut gpui::AsyncApp| {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(step_ms))
                        .await;
                    let finished: bool = this
                        .update(cx, |this, cx| {
                            let ctrl = &mut this.$field.fade;
                            let diff: f32 = target - ctrl.opacity;
                            if diff.abs() < 0.005 {
                                ctrl.opacity = target;
                                ctrl.fade_running = false;
                                cx.notify();
                                return true;
                            }
                            ctrl.opacity += diff * smooth;
                            cx.notify();
                            false
                        })
                        .unwrap_or(true);
                    if finished {
                        break;
                    }
                }
            },
        )
        .detach();
    }};
}

pub(crate) struct GridController {
    pub show: bool,
    pub fade: FadeState,
}

impl GridController {
    pub fn new(fade_ms: u64) -> Self {
        Self {
            show: false,
            fade: FadeState::new(fade_ms),
        }
    }

    pub fn toggle(&mut self, cx: &mut Context<Viewer>) {
        self.show = !self.show;
        self.fade.prepare_toggle(self.show);
        self.start_fade(cx);
    }

    pub fn pulse(&mut self, cx: &mut Context<Viewer>, pulse_ms: u64) {
        self.fade.prepare_toggle(self.show);
        let half_ms: u64 = pulse_ms / 2;
        let step_ms: u64 = 16;
        cx.spawn(
            async move |this: gpui::WeakEntity<Viewer>, cx: &mut gpui::AsyncApp| {
                for _ in 0..(half_ms / step_ms) {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(step_ms))
                        .await;
                    let _ = this.update(cx, |this, cx| {
                        let diff: f32 = 0.2 - this.grid_controller.fade.opacity;
                        if diff.abs() < 0.01 {
                            this.grid_controller.fade.opacity = 0.2;
                        } else {
                            this.grid_controller.fade.opacity += diff * 0.35;
                        }
                        cx.notify();
                    });
                }
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(step_ms))
                        .await;
                    let finished: bool = this
                        .update(cx, |this, cx| {
                            let diff: f32 = this.grid_controller.fade.target_opacity
                                - this.grid_controller.fade.opacity;
                            if diff.abs() < 0.005 {
                                this.grid_controller.fade.opacity =
                                    this.grid_controller.fade.target_opacity;
                                cx.notify();
                                return true;
                            }
                            this.grid_controller.fade.opacity += diff * 0.22;
                            cx.notify();
                            false
                        })
                        .unwrap_or(false);
                    if finished {
                        break;
                    }
                }
            },
        )
        .detach();
    }

    fn start_fade(&mut self, cx: &mut Context<Viewer>) {
        let n = (self.fade.fade_ms as f32 / 16.0).max(1.0);
        let smooth = 1.0 - 0.005f32.powf(1.0 / n);
        fade_start!(cx, self.fade, grid_controller, 16, smooth);
    }
}

pub(crate) struct FocusZonesController {
    pub show: bool,
    pub fade: FadeState,
}

impl FocusZonesController {
    pub fn new(fade_ms: u64) -> Self {
        Self {
            show: false,
            fade: FadeState::new(fade_ms),
        }
    }

    pub fn toggle(&mut self, cx: &mut Context<Viewer>) {
        self.show = !self.show;
        self.fade.prepare_toggle(self.show);
        self.start_fade(cx);
    }

    fn start_fade(&mut self, cx: &mut Context<Viewer>) {
        let n = (self.fade.fade_ms as f32 / 16.0).max(1.0);
        let smooth = 1.0 - 0.005f32.powf(1.0 / n);
        fade_start!(cx, self.fade, focus_zones_controller, 16, smooth);
    }
}

pub(crate) struct OverlayController {
    pub show: bool,
    pub fade: FadeState,
}

impl OverlayController {
    pub fn new(fade_ms: u64) -> Self {
        Self {
            show: false,
            fade: FadeState::new(fade_ms),
        }
    }

    pub fn toggle(&mut self, cx: &mut Context<Viewer>) {
        self.show = !self.show;
        self.fade.prepare_toggle(self.show);
        self.start_fade(cx);
    }

    fn start_fade(&mut self, cx: &mut Context<Viewer>) {
        let n = (self.fade.fade_ms as f32 / 16.0).max(1.0);
        let smooth = 1.0 - 0.005f32.powf(1.0 / n);
        fade_start!(cx, self.fade, overlay_controller, 16, smooth);
    }
}

pub(crate) struct LayersController {
    pub show: bool,
    pub fade: FadeState,
}

impl LayersController {
    pub fn new(fade_ms: u64) -> Self {
        Self {
            show: true,
            fade: FadeState {
                opacity: 1.0,
                target_opacity: 1.0,
                fade_running: false,
                fade_ms,
            },
        }
    }

    pub fn toggle(&mut self, cx: &mut Context<Viewer>) {
        self.show = !self.show;
        self.fade.prepare_toggle(self.show);
        self.start_fade(cx);
    }

    fn start_fade(&mut self, cx: &mut Context<Viewer>) {
        let n = (self.fade.fade_ms as f32 / 16.0).max(1.0);
        let smooth = 1.0 - 0.005f32.powf(1.0 / n);
        fade_start!(cx, self.fade, layers_controller, 16, smooth);
    }
}

pub(crate) struct FocusDimController {
    pub show: bool,
    pub fade: FadeState,
}

impl FocusDimController {
    pub fn new(fade_ms: u64) -> Self {
        Self {
            show: false,
            fade: FadeState::new(fade_ms),
        }
    }

    pub fn toggle(&mut self, cx: &mut Context<Viewer>) {
        self.show = !self.show;
        self.fade.prepare_toggle(self.show);
        self.start_fade(cx);
    }

    fn start_fade(&mut self, cx: &mut Context<Viewer>) {
        let n = (self.fade.fade_ms as f32 / 16.0).max(1.0);
        let smooth = 1.0 - 0.005f32.powf(1.0 / n);
        fade_start!(cx, self.fade, focus_dim_controller, 16, smooth);
    }
}

pub(crate) struct ThermalPoseController {
    pub show: bool,
    pub fade: FadeState,
}

impl ThermalPoseController {
    pub fn new(fade_ms: u64) -> Self {
        Self {
            show: true,
            fade: FadeState::new(fade_ms),
        }
    }

    pub fn toggle(&mut self, cx: &mut Context<Viewer>) {
        self.show = !self.show;
        self.fade.prepare_toggle(self.show);
        self.start_fade(cx);
    }

    fn start_fade(&mut self, cx: &mut Context<Viewer>) {
        let n = (self.fade.fade_ms as f32 / 16.0).max(1.0);
        let smooth = 1.0 - 0.005f32.powf(1.0 / n);
        fade_start!(cx, self.fade, thermal_pose_controller, 16, smooth);
    }
}

pub(crate) struct AnonController {
    pub show: bool,
    pub fade: FadeState,
}

impl AnonController {
    pub fn new(fade_ms: u64) -> Self {
        Self {
            show: false,
            fade: FadeState::new(fade_ms),
        }
    }

    pub fn toggle(&mut self, cx: &mut Context<Viewer>) {
        self.show = !self.show;
        self.fade.prepare_toggle(self.show);
        self.start_fade(cx);
    }

    fn start_fade(&mut self, cx: &mut Context<Viewer>) {
        let n = (self.fade.fade_ms as f32 / 16.0).max(1.0);
        let smooth = 1.0 - 0.005f32.powf(1.0 / n);
        fade_start!(cx, self.fade, anon_controller, 16, smooth);
    }
}
