use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window, prelude::*,
};
use robo_workspace_v2::Workspace;
use std::cell::RefCell;
use std::rc::Rc;
use theme::ActiveTheme;
use ui::prelude::*;
use ui::{
    Icon, IconButton, IconButtonShape, IconName, IconSize, Label, LabelSize, Tooltip, h_flex,
};

use crate::editor_surface::{ActiveEditorStatus, EditorSurface};
use crate::status_display;

pub struct StatusBar {
    focus_handle: FocusHandle,
    workspace: Rc<RefCell<Option<Entity<Workspace>>>>,
    editor: Entity<EditorSurface>,
    pulse_tick: bool,
    _workspace_observer: Option<Subscription>,
    _editor_observer: Subscription,
}

impl StatusBar {
    pub fn new(
        workspace: Rc<RefCell<Option<Entity<Workspace>>>>,
        editor: Entity<EditorSurface>,
        cx: &mut Context<Self>,
    ) -> Self {
        let workspace_observer = workspace
            .borrow()
            .as_ref()
            .map(|workspace| cx.observe(workspace, |_, _, cx| cx.notify()));
        let editor_observer = cx.observe(&editor, |_, _, cx| cx.notify());

        cx.spawn(async move |this: gpui::WeakEntity<StatusBar>, cx: &mut gpui::AsyncApp| {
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
            workspace,
            editor,
            pulse_tick: false,
            _workspace_observer: workspace_observer,
            _editor_observer: editor_observer,
        }
    }
}

impl Focusable for StatusBar {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<()> for StatusBar {}

impl Render for StatusBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors().clone();
        let ws = self.workspace.clone();
        let status = self.editor.read(cx).active_status(cx);
        let icon_size = IconSize::XSmall;

        h_flex()
            .w_full()
            .h(gpui::px(26.0))
            .bg(colors.status_bar_background)
            .items_center()
            .justify_between()
            .px_1p5()
            .gap_1p5()
            .child(
                h_flex()
                    .gap_0p5()
                    .items_center()
                    .min_w_0()
                    .overflow_x_hidden()
                    .child(render_left_dock_toggle(icon_size, ws.clone())),
            )
            .child(render_active_status(&status, self.editor.clone(), self.pulse_tick))
            .child(
                h_flex()
                    .flex_shrink_0()
                    .gap_0p5()
                    .items_center()
                    .overflow_x_hidden()
                    .child(render_bottom_dock_toggle(icon_size, ws.clone()))
                    .child(render_right_dock_toggle(icon_size, ws.clone()))
                    .child(
                        Label::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                            .size(LabelSize::XSmall)
                            .color(Color::Muted),
                    ),
            )
    }
}

pub(crate) fn render_active_status(
    status: &ActiveEditorStatus,
    editor: Entity<EditorSurface>,
    pulse: bool,
) -> impl IntoElement {
    let size = status
        .frame_size
        .map(|(width, height)| format!("{width}x{height}"))
        .unwrap_or_else(|| "no frame".to_string());

    let frame = if status.is_immersive {
        let mut s = format!("frame {}/{}", status.frame_count, status.source_frame_count);
        if let Some(lat) = status.delivery_latency_ms {
            s.push_str(&format!("  {lat:.0}ms"));
        }
        s
    } else if status.frame_count > 0 {
        let mut s = format!("frame {}", status.frame_count);
        if let Some(lat) = status.delivery_latency_ms {
            s.push_str(&format!(" ({lat:.0}ms)"));
        }
        s
    } else {
        status.message.clone()
    };

    h_flex()
        .flex_1()
        .min_w_0()
        .justify_center()
        .gap_1p5()
        .items_center()
        .child(status_display::status_dot(status.state, pulse))
        .child(
            div().max_w(gpui::px(220.0)).child(
                Label::new(format!("{} · {}", status.kind.label(), status.label))
                    .size(LabelSize::XSmall)
                    .color(Color::Default)
                    .truncate(),
            ),
        )
        .child(
            Label::new(status_display::status_label(status.state))
                .size(LabelSize::XSmall)
                .color(status_display::status_color(status.state)),
        )
        .child(fps_sparkline_label(status))
        .child(
            Label::new(size)
                .size(LabelSize::XSmall)
                .color(Color::Muted)
                .truncate(),
        )
        .child(
            div().max_w(gpui::px(220.0)).child(
                Label::new(frame)
                    .size(LabelSize::XSmall)
                    .color(Color::Muted)
                    .truncate(),
            ),
        )
        .when(status.dropped_frame_count > 0, |el| {
            el.child(
                Label::new(format!("{} dropped", status.dropped_frame_count))
                    .size(LabelSize::XSmall)
                    .color(Color::Warning),
            )
        })
        .when(status.render_image_build_ms.is_some(), |el| {
            el.child(
                Label::new(format!(
                    "build {:.0}ms",
                    status.render_image_build_ms.unwrap_or(0.0)
                ))
                .size(LabelSize::XSmall)
                .color(Color::Muted),
            )
        })
        .when(status.canvas_revision.is_some(), |el| {
            el.child(
                Label::new(format!("r{}", status.canvas_revision.unwrap_or(0)))
                    .size(LabelSize::XSmall)
                    .color(Color::Muted),
            )
        })
        .when(status.overlay_visible, |el| {
            el.child(
                h_flex()
                    .gap_0p5()
                    .items_center()
                    .child(
                        Icon::new(IconName::Eye)
                            .size(IconSize::XSmall)
                            .color(Color::Created),
                    )
                    .child(
                        Label::new("Overlay")
                            .size(LabelSize::XSmall)
                            .color(Color::Created),
                    ),
            )
            .when(status.show_grid, |el| {
                el.child(
                    h_flex()
                        .gap_0p5()
                        .items_center()
                        .child(
                            IconButton::new("statusbar-grid", IconName::Box)
                                .shape(IconButtonShape::Square)
                                .icon_size(IconSize::XSmall)
                                .icon_color(Color::Created)
                                .tooltip(Tooltip::text("Click to cycle grid level"))
                                .on_click({
                                    let editor = editor.clone();
                                    move |_, _, cx| {
                                        editor.update(cx, |editor, cx| {
                                            editor.cycle_grid_level(cx);
                                        });
                                    }
                                }),
                        )
                        .child(
                            Label::new(format!("Grid {}", status.grid_label))
                                .size(LabelSize::XSmall)
                                .color(Color::Created),
                        )
                        .when_some(status.cursor_px.clone(), |el, coords| {
                            el.child(
                                Label::new(coords)
                                    .size(LabelSize::XSmall)
                                    .color(Color::Muted),
                            )
                        })
                        .when_some(status.cursor_cell.clone(), |el, cell| {
                            el.child(Label::new(cell).size(LabelSize::XSmall).color(Color::Muted))
                        }),
                )
            })
        })
        .when(status.inference_active || status.body_parts_active || status.scene_active, |el| {
            el.child(render_model_inline(status))
        })
        .when(status.statusbar_config.show_person_count && status.inference_active && status.person_count > 0, |el| {
            let bounce_size = if status.person_count_bounce > 1.05 {
                LabelSize::Small
            } else {
                LabelSize::XSmall
            };
            el.child(
                h_flex().gap_0p5().items_center().child(
                    Label::new(if status.person_count == 1 {
                        format!("1 persona")
                    } else {
                        format!("{} personas", status.person_count)
                    })
                    .size(bounce_size)
                    .color(Color::Created),
                ),
            )
        })
        .when(status.detection_count > status.person_count, |el| {
            el.child(
                Label::new(format!("{} det", status.detection_count))
                    .size(LabelSize::XSmall)
                    .color(Color::Muted),
            )
        })
        .when(status.statusbar_config.show_cursor_coords, |el| {
            el
                .when_some(status.cursor_px.clone(), |el, coords| {
                    el.child(Label::new(coords).size(LabelSize::XSmall).color(Color::Muted))
                })
                .when_some(status.cursor_cell.clone(), |el, cell| {
                    el.child(Label::new(cell).size(LabelSize::XSmall).color(Color::Muted))
                })
        })
}

fn fps_sparkline_label(status: &ActiveEditorStatus) -> impl IntoElement {
    let (text, color) = if status.observed_fps > 0.0 {
        let ratio = (status.observed_fps / status.target_fps.max(0.1)).clamp(0.0, 1.0);
        let blocks = ["·", "▁", "▂", "▃", "▄", "▅", "▆", "█"];
        let level = ((ratio * 7.0).round() as usize).min(7);
        let c = if ratio >= 0.8 {
            Color::Created
        } else if ratio >= 0.4 {
            Color::Modified
        } else {
            Color::Warning
        };
        (format!("{:.0} {}", status.target_fps, blocks[level]), c)
    } else {
        (format!("{:.0} ·", status.target_fps), Color::Muted)
    };
    Label::new(text).size(LabelSize::XSmall).color(color)
}

pub(crate) fn render_immersive_status(
    status: &ActiveEditorStatus,
    pulse: bool,
) -> impl IntoElement {
    h_flex()
        .flex_1()
        .min_w_0()
        .justify_center()
        .gap_1p5()
        .items_center()
        .child(status_display::status_dot(status.state, pulse))
        .child(
            Label::new(status_display::status_label(status.state))
                .size(LabelSize::XSmall)
                .color(status_display::status_color(status.state)),
        )
        .child(fps_sparkline_label(status))
        .when(status.inference_active || status.body_parts_active || status.scene_active, |el| {
            el.child(render_model_inline(status))
        })
        .when(status.statusbar_config.show_person_count && status.inference_active && status.person_count > 0, |el| {
            let bounce_size = if status.person_count_bounce > 1.05 {
                LabelSize::Small
            } else {
                LabelSize::XSmall
            };
            el.child(
                Label::new(if status.person_count == 1 {
                    format!("1 persona")
                } else {
                    format!("{} personas", status.person_count)
                })
                .size(bounce_size)
                .color(Color::Created),
            )
        })
        .when(status.statusbar_config.show_cursor_coords, |el| {
            el
                .when_some(status.cursor_px.clone(), |el, coords| {
                    el.child(Label::new(coords).size(LabelSize::XSmall).color(Color::Muted))
                })
                .when_some(status.cursor_cell.clone(), |el, cell| {
                    el.child(Label::new(cell).size(LabelSize::XSmall).color(Color::Muted))
                })
        })
}

fn render_model_inline(status: &ActiveEditorStatus) -> impl IntoElement {
    let mut parts: Vec<String> = Vec::new();

    if status.inference_active {
        parts.push(format!(
            "yolo {}",
            status.inference_model_name.as_deref().unwrap_or("onnx")
        ));
    }
    if status.body_parts_active {
        let s = if status.body_parts_mask_active {
            "mhp mask".to_string()
        } else if let Some(cell) = status.body_parts_cell_size_px {
            format!("mhp {}px", cell)
        } else {
            "mhp".to_string()
        };
        parts.push(s);
    }
    if status.scene_active {
        let s = if status.scene_mask_active {
            format!("sun {}", status.scene_class_count)
        } else {
            "sun".to_string()
        };
        parts.push(s);
    }

    div().when(!parts.is_empty(), |el| {
        el.child(
            Label::new(parts.join("  "))
                .size(LabelSize::XSmall)
                .color(Color::Muted),
        )
    })
}

fn render_left_dock_toggle(
    icon_size: IconSize,
    ws: Rc<RefCell<Option<Entity<Workspace>>>>,
) -> impl IntoElement {
    IconButton::new("left-dock-toggle", IconName::ThreadsSidebarLeftOpen)
        .shape(IconButtonShape::Square)
        .icon_size(icon_size)
        .icon_color(Color::Muted)
        .tooltip(Tooltip::text("Toggle Left Dock"))
        .on_click(move |_, _, cx| {
            if let Some(ref ws_entity) = *ws.borrow() {
                ws_entity.update(cx, |ws, cx| ws.toggle_left(cx));
            }
        })
}

fn render_bottom_dock_toggle(
    icon_size: IconSize,
    ws: Rc<RefCell<Option<Entity<Workspace>>>>,
) -> impl IntoElement {
    IconButton::new("bottom-dock-toggle", IconName::TerminalAlt)
        .shape(IconButtonShape::Square)
        .icon_size(icon_size)
        .icon_color(Color::Muted)
        .tooltip(Tooltip::text("Toggle Bottom Dock (Debug / Logs)"))
        .on_click(move |_, _, cx| {
            if let Some(ref ws_entity) = *ws.borrow() {
                ws_entity.update(cx, |ws, cx| ws.toggle_bottom(cx));
            }
        })
}

fn render_right_dock_toggle(
    icon_size: IconSize,
    ws: Rc<RefCell<Option<Entity<Workspace>>>>,
) -> impl IntoElement {
    IconButton::new("right-dock-toggle", IconName::ThreadsSidebarRightOpen)
        .shape(IconButtonShape::Square)
        .icon_size(icon_size)
        .icon_color(Color::Muted)
        .tooltip(Tooltip::text("Toggle Right Dock"))
        .on_click(move |_, _, cx| {
            if let Some(ref ws_entity) = *ws.borrow() {
                ws_entity.update(cx, |ws, cx| ws.toggle_right(cx));
            }
        })
}
