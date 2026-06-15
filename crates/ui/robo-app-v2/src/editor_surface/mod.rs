use gpui::px;
use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window, prelude::*,
};
use robo_workspace_v2::Workspace;
use std::cell::RefCell;
use std::rc::Rc;
use theme::ActiveTheme;
use ui::prelude::*;
use ui::{Icon, IconName, IconSize, Label, LabelSize, h_flex, v_flex};

use crate::command_bar;
use crate::config::ToolbarConfig;
use robo_config::StatusBarConfig;
use crate::detection_render;
use crate::status_display;
use crate::statusbar;
use crate::stream_session::{StreamRunState, StreamSession};
use crate::viewers::Viewer;

pub use status::{ActiveEditorStatus, EditorDocumentKind};

mod status;

pub struct EditorSurface {
    focus_handle: FocusHandle,
    stream_session: Entity<StreamSession>,
    viewer: Entity<Viewer>,
    workspace: Rc<RefCell<Option<Entity<Workspace>>>>,
    toolbar_config: ToolbarConfig,
    statusbar_config: StatusBarConfig,
    pulse_tick: bool,
    person_bounce: RefCell<(usize, Option<std::time::Instant>)>,
    last_mouse_activity: RefCell<std::time::Instant>,
    _stream_observer: Subscription,
    _viewer_observer: Subscription,
}

impl EditorSurface {
    pub fn new(
        stream_session: Entity<StreamSession>,
        workspace: Rc<RefCell<Option<Entity<Workspace>>>>,
        overlay_config: crate::config::OverlayConfig,
        focus_zones: Vec<robo_overlay_canvas::FocusZoneRender>,
        toolbar_config: ToolbarConfig,
        statusbar_config: StatusBarConfig,
        cx: &mut Context<Self>,
    ) -> Self {
        let viewer = cx.new(|cx| Viewer::new(stream_session.clone(), overlay_config, cx));

        viewer.update(cx, |v, _| v.set_focus_zones(focus_zones));

        // Apply grid config from resolved stream source
        if let Some(ref grid) = stream_session
            .read(cx)
            .snapshot()
            .source
            .as_ref()
            .and_then(|s| s.grid.clone())
        {
            viewer.update(cx, |v, _| v.set_grid_config(grid.clone()));
        }
        let stream_observer = cx.observe(&stream_session, |_, _, cx| cx.notify());
        let workspace_clone = workspace.clone();
        let viewer_observer = cx.observe(&viewer, move |_: &mut EditorSurface, viewer, cx| {
            let is_immersive = viewer.read(cx).is_immersive();
            if let Some(ref ws) = *workspace_clone.borrow() {
                ws.update(cx, |ws, cx| {
                    ws.set_titlebar_visible(!is_immersive);
                    cx.notify();
                });
            }
            cx.notify();
        });

        cx.spawn(async move |this: gpui::WeakEntity<EditorSurface>, cx: &mut gpui::AsyncApp| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(900))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.pulse_tick = !this.pulse_tick;
                    cx.notify();
                });
            }
        })
        .detach();

        Self {
            focus_handle: cx.focus_handle(),
            stream_session,
            viewer,
            pulse_tick: false,
            person_bounce: RefCell::new((0, None)),
            last_mouse_activity: RefCell::new(std::time::Instant::now()),
            workspace,
            toolbar_config,
            statusbar_config,
            _stream_observer: stream_observer,
            _viewer_observer: viewer_observer,
        }
    }

    #[allow(dead_code)]
    pub fn is_immersive(&self, cx: &App) -> bool {
        self.viewer.read(cx).is_immersive()
    }

    #[allow(dead_code)]
    pub fn toggle_overlay_visibility(&mut self, cx: &mut Context<Self>) {
        self.viewer
            .update(cx, |v, cx| v.toggle_overlay_visibility(cx));
        cx.notify();
    }

    #[allow(dead_code)]
    pub fn toggle_grid(&mut self, cx: &mut Context<Self>) {
        self.viewer.update(cx, |v, cx| v.toggle_grid(cx));
        cx.notify();
    }

    #[allow(dead_code)]
    pub fn cycle_grid_level(&mut self, cx: &mut Context<Self>) {
        self.viewer
            .update(cx, |viewer, cx| viewer.cycle_grid_level(cx));
    }

    pub fn toggle_class_visibility(
        &mut self,
        class_label: &str,
        visible: bool,
        cx: &mut Context<Self>,
    ) {
        self.stream_session.update(cx, |session, _cx| {
            session.toggle_class_visibility(class_label, visible);
        });
        cx.notify();
    }

    pub fn toggle_focus_dim(&mut self, cx: &mut Context<Self>) {
        self.viewer.update(cx, |v, cx| v.toggle_focus_dim(cx));
        cx.notify();
    }

    pub fn is_focus_dim_active(&self, cx: &App) -> bool {
        self.viewer.read(cx).is_focus_dim_active()
    }

    pub fn focus_dim_display(&self, cx: &App) -> (f32, String) {
        let cfg = &self.viewer.read(cx).overlay_config;
        (cfg.focus_dim_opacity, cfg.focus_dim_color.clone())
    }

    #[allow(dead_code)]
    pub fn active_status(&self, cx: &App) -> ActiveEditorStatus {
        let snapshot = self.stream_session.read(cx).snapshot();

        let person_count = snapshot.person_count;
        {
            let mut bounce = self.person_bounce.borrow_mut();
            if person_count != bounce.0 && person_count > 0 {
                bounce.0 = person_count;
                bounce.1 = Some(std::time::Instant::now());
            }
        }

        let bounce_scale = {
            let bounce = self.person_bounce.borrow();
            bounce.1.map_or(1.0, |t| {
                let elapsed = t.elapsed().as_secs_f32();
                if elapsed < 0.3 {
                    1.0 + 0.25 * (1.0 - elapsed / 0.3).powi(2)
                } else {
                    1.0
                }
            })
        };

        ActiveEditorStatus {
            kind: EditorDocumentKind::Stream,
            label: snapshot
                .source
                .as_ref()
                .map(|source| source.label.clone())
                .unwrap_or_else(|| "No stream".to_string()),
            state: snapshot.state,
            target_fps: snapshot.target_fps,
            observed_fps: snapshot.observed_fps,
            frame_size: snapshot.frame_size,
            frame_count: snapshot.frame_count,
            source_frame_count: snapshot.source_frame_count,
            delivery_latency_ms: snapshot.delivery_latency_ms,
            is_immersive: self.viewer.read(cx).is_immersive(),
            overlay_visible: self.viewer.read(cx).is_overlay_visible(),
            show_grid: self.viewer.read(cx).is_grid_visible(),
            grid_label: self.viewer.read(cx).grid_label(),
            cursor_px: self
                .viewer
                .read(cx)
                .cursor_px()
                .map(|(x, y)| format!("({x}, {y})")),
            cursor_cell: self.viewer.read(cx).cursor_cell(),
            message: snapshot.message,
            inference_active: snapshot.inference_active,
            inference_can_start: snapshot.inference_can_start,
            inference_model_name: snapshot.inference_model_name,
            scene_active: snapshot.scene_active,
            scene_available: snapshot.scene_available,
            scene_model_name: snapshot.scene_model_name,
            scene_mask_active: snapshot.scene_mask_active,
            scene_class_count: snapshot.scene_class_count,
            body_parts_active: snapshot.body_parts_active,
            body_parts_available: snapshot.body_parts_available,
            body_parts_model_name: snapshot.body_parts_model_name,
            body_parts_mask_active: snapshot.body_parts_mask_active,
            body_parts_cell_count: snapshot.body_parts_cell_count,
            body_parts_polygon_count: snapshot.body_parts_polygon_count,
            body_parts_cell_size_px: snapshot.body_parts_cell_size_px,
            detection_count: snapshot.detection_count,
            person_count: snapshot.person_count,
            person_count_bounce: bounce_scale,
            detections: snapshot.detections,
            statusbar_config: self.statusbar_config.clone(),
            dropped_frame_count: snapshot.dropped_frame_count,
            render_image_build_ms: snapshot.render_image_build_ms,
            canvas_revision: snapshot.canvas_revision,
        }
    }
}

impl Focusable for EditorSurface {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<()> for EditorSurface {}

impl Render for EditorSurface {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors().clone();
        let snapshot = self.stream_session.read(cx).snapshot();
        let is_immersive = self.viewer.read(cx).is_immersive();

        if is_immersive {
            let status = self.active_status(cx);

            let toolbar_opacity = {
                let idle = self.last_mouse_activity.borrow().elapsed().as_secs_f32();
                if idle > 3.0 {
                    ((1.0 - (idle - 3.0) / 0.8).max(0.0)).min(1.0)
                } else {
                    1.0
                }
            };

            let la = self.last_mouse_activity.clone();
            let exit_immersive_session = self.stream_session.clone();
            let exit_immersive_ws = self.workspace.clone();
            return div()
                .size_full()
                .bg(gpui::black())
                .relative()
                .on_mouse_move(move |_, _, _| {
                    *la.borrow_mut() = std::time::Instant::now();
                })
                .child(self.viewer.clone())
                .child(
                    div()
                        .absolute()
                        .top_2()
                        .right_2()
                        .child(
                            ui::IconButton::new("exit-immersive", ui::IconName::Close)
                                .shape(ui::IconButtonShape::Square)
                                .icon_size(ui::IconSize::Small)
                                .icon_color(Color::Muted)
                                .tooltip(ui::Tooltip::text("Exit fullscreen (Esc)"))
                                .on_click({
                                    let viewer = self.viewer.clone();
                                    let session = exit_immersive_session.clone();
                                    let ws = exit_immersive_ws.clone();
                                    move |_, _, cx| {
                                        session.update(cx, |s, cx| {
                                            s.stop(cx);
                                        });
                                        viewer.update(cx, |v, cx| v.exit_immersive(cx));
                                        if let Some(ref ws_ent) = *ws.borrow() {
                                            ws_ent.update(cx, |w, _cx| w.set_titlebar_visible(true));
                                        }
                                    }
                                }),
                        ),
                )
                .child(div().absolute().top_0().left_0().right_0().opacity(toolbar_opacity).child(
                    command_bar::stream_editor_toolbar(
                        &self.stream_session,
                        &self.viewer,
                        &self.workspace,
                        &self.toolbar_config,
                        &colors,
                        cx,
                    ),
                ))
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .bg(colors.status_bar_background.opacity(0.85))
                        .h(gpui::px(26.0))
                        .flex()
                        .items_center()
                        .child(statusbar::render_immersive_status(&status, self.pulse_tick)),
                )
                .child(render_immersive_detections_overlay(&status, &colors))
                .into_any_element();
        }

        v_flex()
            .size_full()
            .bg(colors.editor_background)
            .child(render_tabs(
                snapshot
                    .source
                    .as_ref()
                    .map(|source| source.label.as_str())
                    .unwrap_or("No stream"),
                snapshot.state,
                &colors,
            ))
            .child(command_bar::stream_editor_toolbar(
                &self.stream_session,
                &self.viewer,
                &self.workspace,
                &self.toolbar_config,
                &colors,
                cx,
            ))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_hidden()
                    .relative()
                    .child(self.viewer.clone()),
            )
            .into_any_element()
    }
}

fn render_tabs(
    active_label: &str,
    state: StreamRunState,
    colors: &theme::ThemeColors,
) -> impl IntoElement {
    h_flex()
        .w_full()
        .h(px(30.0))
        .min_h(px(30.0))
        .bg(colors.tab_bar_background)
        .border_b_1()
        .border_color(colors.border_variant)
        .child(active_tab(active_label, state, colors))
        .child(div().flex_1().h_full())
}

fn active_tab(label: &str, state: StreamRunState, colors: &theme::ThemeColors) -> impl IntoElement {
    h_flex()
        .h_full()
        .max_w(px(220.0))
        .min_w(px(132.0))
        .items_center()
        .gap_1()
        .px_2()
        .bg(colors.tab_active_background)
        .border_r_1()
        .border_color(colors.border_variant)
        .child(
            Icon::new(IconName::PlayFilled)
                .size(IconSize::XSmall)
                .color(status_display::status_color(state)),
        )
        .child(
            div().flex_1().min_w(px(0.0)).child(
                Label::new(label.to_string())
                    .size(LabelSize::Small)
                    .color(Color::Default)
                    .truncate(),
            ),
        )
        .child(
            Icon::new(IconName::GenericClose)
                .size(IconSize::XSmall)
                .color(Color::Disabled),
        )
}

// ── Immersive detection overlay ─────────────────
// Floats on the viewer when in fullscreen immersive mode.
// Shows real-time detection counts and class confidence.

fn render_immersive_detections_overlay(
    status: &ActiveEditorStatus,
    colors: &theme::ThemeColors,
) -> impl IntoElement {
    if !status.inference_active || status.detections.is_empty() {
        return div().into_any_element();
    }
    detection_render::render_immersive_overlay(
        &status.detections,
        status.detection_count,
        status.person_count,
        colors,
    )
    .into_any_element()
}
