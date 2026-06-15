use std::cell::RefCell;
use std::rc::Rc;

use gpui::{App, Entity, SharedString, prelude::*, px};
use robo_workspace_v2::Workspace;
use ui::prelude::*;
use ui::{IconButton, IconButtonShape, IconName, IconSize, Label, LabelSize, Tooltip, h_flex};

use crate::config::ToolbarConfig;
use crate::status_display::status_dot;
use crate::stream_session::{StreamRunState, StreamSession};
use crate::viewers::Viewer;

pub fn stream_editor_toolbar(
    session: &Entity<StreamSession>,
    viewer: &Entity<Viewer>,
    workspace: &Rc<RefCell<Option<Entity<Workspace>>>>,
    config: &ToolbarConfig,
    colors: &theme::ThemeColors,
    cx: &App,
) -> impl IntoElement {
    let snapshot = session.read(cx).snapshot();
    let label = snapshot
        .source
        .as_ref()
        .map(|source| source.label.clone())
        .unwrap_or_else(|| "No stream".to_string());
    let detail = snapshot
        .source
        .as_ref()
        .map(|source| source.redacted_detail.clone())
        .unwrap_or_else(|| "project.toml".to_string());
    let zoom_label = viewer.read(cx).zoom_label();
    let is_immersive = viewer.read(cx).is_immersive();
    let overlay_visible = viewer.read(cx).is_overlay_visible();
    let show_grid = viewer.read(cx).is_grid_visible();
    let grid_label = viewer.read(cx).grid_label();
    let show_focus_zones = viewer.read(cx).is_focus_zones_visible();
    let focus_zones_count = viewer.read(cx).focus_zones_count();
    let show_layers = viewer.read(cx).is_layers_visible();
    let layers_count = viewer.read(cx).layers_count();
    let show_thermal_pose = viewer.read(cx).is_thermal_pose_visible();
    let overlay_enabled = snapshot
        .source
        .as_ref()
        .map(|s| s.overlay_enabled)
        .unwrap_or(false);
    let inference_active = snapshot.inference_active;
    let inference_can_start = snapshot.inference_can_start;
    let inference_model_name = snapshot.inference_model_name.clone();
    let body_parts_available = snapshot.body_parts_available;
    let body_parts_requested = snapshot.body_parts_requested;
    let body_parts_can_toggle =
        body_parts_available && inference_active && snapshot.state == StreamRunState::Live;
    let thermal_pose_can_toggle = show_thermal_pose
        || (overlay_enabled && inference_active && snapshot.state == StreamRunState::Live);
    let focused = workspace
        .borrow()
        .as_ref()
        .map(|workspace| workspace.read(cx).is_center_focused())
        .unwrap_or(false);

    // ── Right-side items resolved from TOML config ──
    let mut right = h_flex().flex_shrink_0().gap_0p5().items_center();

    for item in &config.items {
        match item.as_str() {
            "status-dot" | "stream-label" => {
                // Handled in left group below
            }
            "|" => {
                right = right.child(separator(colors));
            }
            "play" => {
                right = right.child(
                    command_button(
                        "stream-editor-connect",
                        IconName::PlayFilled,
                        "Connect stream",
                        snapshot.can_start(),
                    )
                    .on_click({
                        let s = session.clone();
                        move |_, _, cx| {
                            s.update(cx, |session, cx| session.start(cx));
                        }
                    }),
                );
            }
            "stop" => {
                right = right.child(
                    command_button(
                        "stream-editor-stop",
                        IconName::Stop,
                        "Stop stream",
                        snapshot.can_stop(),
                    )
                    .on_click({
                        let s = session.clone();
                        move |_, _, cx| {
                            s.update(cx, |session, cx| session.stop(cx));
                        }
                    }),
                );
            }
            "inference-toggle" => {
                let tooltip = if inference_active {
                    if let Some(ref name) = inference_model_name {
                        format!("Inference active · {name} — click to stop")
                    } else {
                        "Inference active — click to stop".to_string()
                    }
                } else if inference_can_start {
                    if let Some(ref name) = inference_model_name {
                        format!("Start inference · {name}")
                    } else {
                        "Start inference".to_string()
                    }
                } else if snapshot.state == StreamRunState::Live {
                    "Inference not configured".to_string()
                } else {
                    "Stream must be live to start inference".to_string()
                };
                right = right.child(
                    command_button(
                        "stream-editor-inference",
                        IconName::AiZed,
                        tooltip,
                        inference_can_start || inference_active,
                    )
                    .icon_color(if inference_active {
                        Color::Created
                    } else {
                        Color::Muted
                    })
                    .on_click({
                        let s = session.clone();
                        move |_, _, cx| {
                            s.update(cx, |session, cx| session.toggle_inference(cx));
                        }
                    }),
                );
            }
            "body-parts-toggle" => {
                if body_parts_available {
                    let tooltip = if !inference_active {
                        "Start inference first"
                    } else if body_parts_requested {
                        "Unload MHP body-parts"
                    } else {
                        "Load MHP body-parts"
                    };
                    right = right.child(
                        command_button(
                            "stream-editor-body-parts",
                            IconName::Person,
                            tooltip,
                            body_parts_can_toggle,
                        )
                        .icon_color(if body_parts_requested && snapshot.body_parts_mask_active {
                            Color::Created
                        } else {
                            Color::Muted
                        })
                        .on_click({
                            let s = session.clone();
                            move |_, _, cx| {
                                s.update(cx, |session, cx| session.toggle_body_parts(cx));
                            }
                        }),
                    );
                }
            }
            "thermal-pose-toggle" => {
                let tooltip = if show_thermal_pose {
                    "Hide thermal pose overlay"
                } else if !inference_active {
                    "Start inference first"
                } else if !overlay_enabled {
                    "Overlay not available for this stream"
                } else {
                    "Show thermal pose overlay"
                };
                right = right.child(
                    command_button(
                        "stream-editor-thermal-pose",
                        IconName::Crosshair,
                        tooltip,
                        thermal_pose_can_toggle,
                    )
                    .icon_color(if show_thermal_pose {
                        Color::Created
                    } else {
                        Color::Muted
                    })
                    .on_click({
                        let v = viewer.clone();
                        move |_, _, cx| {
                            v.update(cx, |viewer, cx| viewer.toggle_thermal_pose(cx));
                        }
                    }),
                );
            }
            "anon-toggle" => {
                let show_anon = viewer.read(cx).is_anon_visible();
                let tooltip = if show_anon {
                    "Exit privacy mode"
                } else {
                    "Privacy mode (anonymize person)"
                };
                right = right.child(
                    command_button(
                        "stream-editor-anon",
                        IconName::EyeOff,
                        tooltip,
                        true,
                    )
                    .icon_color(if show_anon {
                        Color::Created
                    } else {
                        Color::Muted
                    })
                    .on_click({
                        let v = viewer.clone();
                        move |_, _, cx| {
                            v.update(cx, |viewer, cx| viewer.toggle_anon(cx));
                        }
                    }),
                );
            }
            "zoom-out" => {
                right = right.child(
                    command_button("stream-editor-zoom-out", IconName::Dash, "Zoom out", true)
                        .on_click({
                            let v = viewer.clone();
                            move |_, _, cx| {
                                v.update(cx, |viewer, cx| viewer.zoom_out(cx));
                            }
                        }),
                );
            }
            "zoom-fit" => {
                right = right.child(
                    command_button(
                        "stream-editor-fit",
                        IconName::Crosshair,
                        "Fit to view",
                        true,
                    )
                    .on_click({
                        let v = viewer.clone();
                        move |_, _, cx| {
                            v.update(cx, |viewer, cx| viewer.fit_to_view(cx));
                        }
                    }),
                );
                right = right.child(
                    div().w(px(46.0)).items_center().justify_center().child(
                        Label::new(zoom_label.clone())
                            .size(LabelSize::XSmall)
                            .color(Color::Muted),
                    ),
                );
            }
            "zoom-in" => {
                right = right.child(
                    command_button("stream-editor-zoom-in", IconName::Plus, "Zoom in", true)
                        .on_click({
                            let v = viewer.clone();
                            move |_, _, cx| {
                                v.update(cx, |viewer, cx| viewer.zoom_in(cx));
                            }
                        }),
                );
            }
            "focus-mode" => {
                right = right.child(
                    command_button(
                        "stream-editor-focus",
                        if focused {
                            IconName::GenericRestore
                        } else {
                            IconName::GenericMaximize
                        },
                        if focused {
                            "Exit focus mode"
                        } else {
                            "Focus editor"
                        },
                        true,
                    )
                    .on_click({
                        let ws = workspace.clone();
                        move |_, _, cx| {
                            if let Some(ref workspace) = *ws.borrow() {
                                workspace.update(cx, |ws, cx| ws.toggle_focus_center(cx));
                            }
                        }
                    }),
                );
            }
            "fullscreen" => {
                right = right.child(
                    command_button(
                        "stream-editor-fullscreen",
                        IconName::MaximizeAlt,
                        "Toggle fullscreen",
                        true,
                    )
                    .on_click(move |_, window, _| {
                        window.toggle_fullscreen();
                    }),
                );
            }
            "overlay-toggle" => {
                right = right.child(
                    command_button(
                        "stream-editor-overlay",
                        if overlay_visible {
                            IconName::Eye
                        } else {
                            IconName::EyeOff
                        },
                        if overlay_enabled {
                            if overlay_visible {
                                "Hide overlay"
                            } else {
                                "Show overlay"
                            }
                        } else {
                            "Overlay not available for this stream"
                        },
                        overlay_enabled,
                    )
                    .on_click({
                        let v = viewer.clone();
                        move |_, _, cx| {
                            v.update(cx, |v, cx| v.toggle_overlay_visibility(cx));
                        }
                    }),
                );
            }
            "grid-toggle" => {
                right = right.child(
                    command_button(
                        "stream-editor-grid",
                        IconName::Box,
                        if show_grid {
                            format!("Grid · {grid_label} — click to cycle   [G]")
                        } else {
                            format!("Show grid · {grid_label}   [G]")
                        },
                        overlay_enabled && overlay_visible,
                    )
                    .on_click({
                        let v = viewer.clone();
                        move |_, _, cx| {
                            v.update(cx, |v, cx| {
                                if v.is_grid_visible() {
                                    v.cycle_grid_level(cx);
                                } else {
                                    v.toggle_grid(cx);
                                }
                            });
                        }
                    }),
                );
            }
            "zones-toggle" => {
                if focus_zones_count > 0 {
                    right = right.child(
                        command_button(
                            "stream-editor-focus-zones",
                            IconName::Box,
                            if show_focus_zones {
                                format!("Focus zones · {focus_zones_count}   [F]")
                            } else {
                                format!("Show focus zones · {focus_zones_count}   [F]")
                            },
                            overlay_enabled && overlay_visible,
                        )
                        .on_click({
                            let v = viewer.clone();
                            move |_, _, cx| {
                                v.update(cx, |v, cx| v.toggle_focus_zones(cx));
                            }
                        }),
                    );
                }
            }
            "layers-toggle" => {
                if layers_count > 0 {
                    right = right.child(
                        command_button(
                            "stream-editor-layers",
                            IconName::ListTree,
                            if show_layers {
                                format!("Layers · {layers_count}   [L]")
                            } else {
                                format!("Show layers · {layers_count}   [L]")
                            },
                            overlay_enabled && overlay_visible,
                        )
                        .on_click({
                            let v = viewer.clone();
                            move |_, _, cx| {
                                v.update(cx, |v, cx| v.toggle_layers(cx));
                            }
                        }),
                    );
                }
            }
            "immersive-toggle" => {
                right = right.child(
                    command_button(
                        "stream-editor-immersive",
                        if is_immersive {
                            IconName::Minimize
                        } else {
                            IconName::Maximize
                        },
                        if is_immersive {
                            "Exit immersive view"
                        } else {
                            "Enter immersive view"
                        },
                        snapshot.state == StreamRunState::Live,
                    )
                    .on_click({
                        let v = viewer.clone();
                        move |_, window, cx| {
                            v.update(cx, |v, cx| v.toggle_immersive(cx));
                            window.toggle_fullscreen();
                        }
                    }),
                );
            }
            _ => {
                eprintln!("[toolbar] unknown item: {item}");
            }
        }
    }

    h_flex()
        .w_full()
        .h(px(34.0))
        .min_h(px(34.0))
        .items_center()
        .justify_between()
        .gap_2()
        .px_2()
        .when(is_immersive, |el| {
            el.bg(colors.editor_background.opacity(0.85))
        })
        .when(!is_immersive, |el| {
            el.bg(colors.editor_background)
                .border_b_1()
                .border_color(colors.border_variant)
        })
        .child(
            h_flex()
                .min_w_0()
                .gap_1p5()
                .items_center()
                .child(status_dot(snapshot.state, false))
                .child(
                    div().max_w(px(220.0)).child(
                        Label::new(label)
                            .size(LabelSize::Small)
                            .color(if snapshot.state == StreamRunState::Missing {
                                Color::Disabled
                            } else {
                                Color::Default
                            })
                            .truncate(),
                    ),
                )
                .child(
                    div().flex_1().min_w(px(0.0)).child(
                        Label::new(detail)
                            .size(LabelSize::XSmall)
                            .color(if snapshot.state == StreamRunState::Error {
                                Color::Warning
                            } else {
                                Color::Muted
                            })
                            .truncate(),
                    ),
                ),
        )
        .child(right)
}

fn command_button(
    id: &'static str,
    icon: IconName,
    tooltip: impl Into<SharedString>,
    enabled: bool,
) -> IconButton {
    let tip: SharedString = tooltip.into();
    IconButton::new(id, icon)
        .shape(IconButtonShape::Square)
        .icon_size(IconSize::XSmall)
        .icon_color(Color::Muted)
        .disabled(!enabled)
        .tooltip(Tooltip::text(tip))
}

fn separator(colors: &theme::ThemeColors) -> impl IntoElement {
    div()
        .w(px(1.0))
        .h(px(16.0))
        .bg(colors.border_variant)
        .flex_shrink_0()
}
