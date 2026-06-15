mod controllers;
mod frame_cache;
pub(crate) mod render;

use frame_cache::FrameCache;

use gpui::*;
use ui::prelude::*;

use crate::config::OverlayConfig;
use crate::stream_session::StreamSession;
use controllers::{
    AnonController, FocusDimController, FocusZonesController, GridController, LayersController,
    OverlayController, ThermalPoseController,
};
use robo_contracts::geometry::ImageSize;
use robo_overlay_canvas::OverlayState;

const MIN_ZOOM: f32 = 0.1;
const MAX_ZOOM: f32 = 8.0;
const ZOOM_STEP: f32 = 1.2;

#[derive(Clone, Copy)]
pub(crate) enum ViewerZoom {
    Fit,
    Scale(f32),
}

pub struct Viewer {
    focus_handle: FocusHandle,
    stream_session: Entity<StreamSession>,
    pub(crate) zoom: ViewerZoom,
    pub(crate) immersive: bool,
    pub(crate) frame_cache: FrameCache,
    pub(crate) overlay_state: OverlayState,
    pub(crate) overlay_controller: OverlayController,
    pub(crate) grid_controller: GridController,
    pub(crate) focus_zones_controller: FocusZonesController,
    pub(crate) layers_controller: LayersController,
    pub(crate) focus_dim_controller: FocusDimController,
    pub(crate) thermal_pose_controller: ThermalPoseController,
    pub(crate) anon_controller: AnonController,
    pub(crate) hover_position: Option<Point<Pixels>>,
    pub(crate) overlay_config: OverlayConfig,
    stream_went_live_at: Option<std::time::Instant>,
    _stream_observer: Subscription,
}

impl Viewer {
    pub fn new(
        stream_session: Entity<StreamSession>,
        overlay_config: OverlayConfig,
        cx: &mut Context<Self>,
    ) -> Self {
        let stream_observer = cx.observe(&stream_session, |_, _, cx| cx.notify());
        Self {
            focus_handle: cx.focus_handle(),
            stream_session,
            zoom: ViewerZoom::Fit,
            immersive: false,
            frame_cache: FrameCache::new(),
            overlay_state: OverlayState::new(ImageSize {
                width: 1,
                height: 1,
            }),
            overlay_controller: OverlayController::new(overlay_config.overlay_fade_ms),
            grid_controller: GridController::new(overlay_config.grid_fade_ms),
            focus_zones_controller: FocusZonesController::new(overlay_config.grid_fade_ms),
            layers_controller: LayersController::new(overlay_config.grid_fade_ms),
            focus_dim_controller: FocusDimController::new(overlay_config.grid_fade_ms),
            thermal_pose_controller: ThermalPoseController::new(overlay_config.overlay_fade_ms),
            anon_controller: AnonController::new(overlay_config.overlay_fade_ms),
            hover_position: None,
            overlay_config,
            stream_went_live_at: None,
            _stream_observer: stream_observer,
        }
    }

    pub fn toggle_immersive(&mut self, cx: &mut Context<Self>) {
        self.immersive = !self.immersive;
        cx.notify();
    }

    pub fn exit_immersive(&mut self, cx: &mut Context<Self>) {
        if self.immersive {
            self.immersive = false;
            cx.notify();
        }
    }

    pub fn is_immersive(&self) -> bool {
        self.immersive
    }

    pub fn toggle_overlay_visibility(&mut self, cx: &mut Context<Self>) {
        self.overlay_controller.toggle(cx);
    }

    pub fn is_overlay_visible(&self) -> bool {
        self.overlay_controller.show
    }

    pub fn toggle_grid(&mut self, cx: &mut Context<Self>) {
        self.grid_controller.toggle(cx);
    }

    pub fn is_grid_visible(&self) -> bool {
        self.grid_controller.show
    }

    pub fn grid_label(&self) -> String {
        self.overlay_state.grid.label()
    }

    pub fn cycle_grid_level(&mut self, cx: &mut Context<Self>) {
        let current = self.overlay_state.grid.spatial.cell_size;
        let next = self.overlay_state.grid.next_level(current);
        self.overlay_state.grid.spatial.cell_size = next;
        self.pulse_grid(cx);
    }

    pub fn cursor_px(&self) -> Option<(u32, u32)> {
        self.hover_position.map(|pos| {
            let x = pos.x / px(1.0);
            let y = pos.y / px(1.0);
            (x as u32, y as u32)
        })
    }

    pub fn cursor_cell(&self) -> Option<String> {
        let (px_x, px_y) = self.cursor_px()?;
        let src = self.overlay_state.source_size;
        if src.width == 0 || src.height == 0 {
            return None;
        }
        let grid = &self.overlay_state.grid;
        let grid_id = grid.spatial.grid_id;
        let level = if grid.spatial.encode_level > 0 {
            grid.spatial.encode_level
        } else {
            let cells_w = ((src.width as f32) / (grid.spatial.cell_size as f32)).round() as u32;
            let cells_h = ((src.height as f32) / (grid.spatial.cell_size as f32)).round() as u32;
            let max_dim = cells_w.max(cells_h);
            (max_dim as f64).log2().ceil() as u8
        };
        let cell =
            robo_spatial::GridCellId::from_pixel(grid_id, level, px_x, px_y, src.width, src.height);
        Some(cell.display())
    }

    pub fn set_grid_config(&mut self, config: robo_overlay_canvas::GridRenderConfig) {
        self.overlay_state.grid = config;
    }

    pub fn set_focus_zones(&mut self, zones: Vec<robo_overlay_canvas::FocusZoneRender>) {
        self.overlay_state.focus_zones = zones;
    }

    pub fn toggle_focus_zones(&mut self, cx: &mut Context<Self>) {
        if self.overlay_state.focus_zones.is_empty() {
            return;
        }
        self.focus_zones_controller.toggle(cx);
    }

    pub fn is_focus_zones_visible(&self) -> bool {
        self.focus_zones_controller.show
    }

    pub fn focus_zones_count(&self) -> usize {
        self.overlay_state.focus_zones.len()
    }

    pub fn toggle_focus_dim(&mut self, cx: &mut Context<Self>) {
        self.focus_dim_controller.toggle(cx);
    }

    pub fn is_focus_dim_active(&self) -> bool {
        self.focus_dim_controller.show
    }

    pub fn toggle_thermal_pose(&mut self, cx: &mut Context<Self>) {
        if !self.thermal_pose_controller.show && !self.overlay_controller.show {
            self.overlay_controller.toggle(cx);
        }
        self.thermal_pose_controller.toggle(cx);
    }

    pub fn is_thermal_pose_visible(&self) -> bool {
        self.thermal_pose_controller.show
    }

    pub fn toggle_anon(&mut self, cx: &mut Context<Self>) {
        self.anon_controller.toggle(cx);
    }

    pub fn is_anon_visible(&self) -> bool {
        self.anon_controller.show
    }

    pub fn toggle_layers(&mut self, cx: &mut Context<Self>) {
        if self.overlay_state.layers.is_empty() {
            return;
        }
        self.layers_controller.toggle(cx);
    }

    pub fn is_layers_visible(&self) -> bool {
        self.layers_controller.show
    }

    pub fn layers_count(&self) -> usize {
        self.overlay_state.layers.len()
    }

    fn pulse_grid(&mut self, cx: &mut Context<Self>) {
        self.grid_controller
            .pulse(cx, self.overlay_config.grid_pulse_ms);
    }

    pub fn zoom_in(&mut self, cx: &mut Context<Self>) {
        self.zoom = ViewerZoom::Scale((self.zoom_scale() * ZOOM_STEP).clamp(MIN_ZOOM, MAX_ZOOM));
        cx.notify();
    }

    pub fn zoom_out(&mut self, cx: &mut Context<Self>) {
        self.zoom = ViewerZoom::Scale((self.zoom_scale() / ZOOM_STEP).clamp(MIN_ZOOM, MAX_ZOOM));
        cx.notify();
    }

    pub fn fit_to_view(&mut self, cx: &mut Context<Self>) {
        self.zoom = ViewerZoom::Fit;
        cx.notify();
    }

    pub fn zoom_label(&self) -> String {
        match self.zoom {
            ViewerZoom::Fit => "Fit".to_string(),
            ViewerZoom::Scale(scale) => format!("{:.0}%", scale * 100.0),
        }
    }

    fn zoom_scale(&self) -> f32 {
        match self.zoom {
            ViewerZoom::Fit => 1.0,
            ViewerZoom::Scale(scale) => scale,
        }
    }

    fn update_overlay_source_size(&mut self, frame_size: Option<(u32, u32)>) {
        if let Some((w, h)) = frame_size {
            self.overlay_state.source_size = ImageSize {
                width: w,
                height: h,
            };
        }
    }
}

impl Focusable for Viewer {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<()> for Viewer {}

impl Render for Viewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors().clone();
        let snapshot = self.stream_session.read(cx).snapshot();

        div()
            .size_full()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => {
                        if this.immersive {
                            this.exit_immersive(cx);
                            window.toggle_fullscreen();
                        } else {
                            window.toggle_fullscreen();
                        }
                    }
                    "g" if !event.keystroke.modifiers.control && this.overlay_controller.show => {
                        if this.grid_controller.show {
                            this.cycle_grid_level(cx);
                        } else {
                            this.toggle_grid(cx);
                        }
                    }
                    "f" if !event.keystroke.modifiers.control && this.overlay_controller.show => {
                        this.toggle_focus_zones(cx);
                    }
                    _ => {}
                }
            }))
            .child(self.render_content(snapshot, window, &colors, cx))
    }
}
