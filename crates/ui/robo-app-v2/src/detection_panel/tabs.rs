use std::collections::{BTreeMap, HashMap};

use gpui::{Entity, prelude::*};
use robo_config::parse_grid_color;
use robo_overlay_canvas::r8_to_hsla;
use ui::prelude::*;
use ui::{Icon, IconName, IconSize, Label, LabelSize, h_flex, v_flex};

use crate::detection_render;
use crate::editor_surface::{ActiveEditorStatus, EditorSurface};
use crate::stream_session::{DetectionInfo, KeypointInfo};

use super::DetectionPanel;
use super::list_state::{DetectionListState, Freshness};

// ── Detections tab ──────────────────────────────

pub(crate) fn render_detections_tab(
    status: &ActiveEditorStatus,
    list_state: &DetectionListState,
    colors: &theme::ThemeColors,
    cx: &mut gpui::Context<DetectionPanel>,
) -> impl IntoElement {
    let is_live = status.state == crate::stream_session::StreamRunState::Live;
    let has_detections = !status.detections.is_empty();
    let inference_on = status.inference_active;
    let panel = cx.entity().clone();

    v_flex()
        .flex_1()
        .overflow_hidden()
        .when(status.scene_active, |el| {
            el.child(scene_summary_row(status, colors))
        })
        .when(status.body_parts_active, |el| {
            el.child(body_parts_summary_row(status, colors))
        })
        .when(!inference_on, |el| {
            el.child(
                v_flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .child(
                        Icon::new(IconName::AiZed)
                            .size(IconSize::Medium)
                            .color(Color::Disabled),
                    )
                    .child(
                        Label::new("Inferencia inactiva")
                            .size(LabelSize::Small)
                            .color(Color::Muted),
                    )
                    .child(
                        Label::new("Activa la inferencia con el boton 🧠 en la toolbar")
                            .size(LabelSize::XSmall)
                            .color(Color::Disabled),
                    ),
            )
        })
        .when(inference_on && !is_live, |el| {
            el.child(
                v_flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .child(
                        Icon::new(IconName::PlayFilled)
                            .size(IconSize::Medium)
                            .color(Color::Disabled),
                    )
                    .child(
                        Label::new("Esperando stream...")
                            .size(LabelSize::Small)
                            .color(Color::Muted),
                    ),
            )
        })
        .when(inference_on && is_live && !has_detections, |el| {
            el.child(
                v_flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .child(
                        Icon::new(IconName::EyeOff)
                            .size(IconSize::Medium)
                            .color(Color::Disabled),
                    )
                    .child(
                        Label::new("Sin detecciones")
                            .size(LabelSize::Small)
                            .color(Color::Muted),
                    )
                    .child(
                        Label::new("El modelo no encontro objetos en este frame")
                            .size(LabelSize::XSmall)
                            .color(Color::Disabled),
                    ),
            )
        })
        .when(is_live && has_detections, |el| {
            el.child(v_flex().children(status.detections.iter().map(|det| {
                detection_row(
                    det,
                    list_state.is_expanded(&det.detection_id),
                    list_state.freshness(&det.detection_id),
                    list_state.phantoms_for(&det.detection_id),
                    colors,
                    panel.clone(),
                )
            })))
        })
}

fn scene_summary_row(status: &ActiveEditorStatus, colors: &theme::ThemeColors) -> impl IntoElement {
    let model = status.scene_model_name.as_deref().unwrap_or("FCN-SUN-RGBD");
    let summary = if status.scene_mask_active {
        format!("mask overlay · {} classes", status.scene_class_count)
    } else {
        "waiting for mask".to_string()
    };

    h_flex()
        .w_full()
        .h(gpui::px(26.0))
        .px_2()
        .items_center()
        .gap_1p5()
        .bg(colors.editor_background.opacity(0.45))
        .border_b_1()
        .border_color(colors.border_variant)
        .child(
            Icon::new(IconName::Box)
                .size(IconSize::XSmall)
                .color(Color::Accent),
        )
        .child(
            Label::new(model)
                .size(LabelSize::XSmall)
                .color(Color::Muted),
        )
        .child(div().flex_1())
        .child(
            Label::new(summary)
                .size(LabelSize::XSmall)
                .color(Color::Accent),
        )
}

fn body_parts_summary_row(
    status: &ActiveEditorStatus,
    colors: &theme::ThemeColors,
) -> impl IntoElement {
    let cell_size = status
        .body_parts_cell_size_px
        .map(|size| format!("{size}px"))
        .unwrap_or_else(|| "grid".to_string());
    let model = status.body_parts_model_name.as_deref().unwrap_or("FCN-MHP");
    let summary = if status.body_parts_mask_active {
        "mask overlay".to_string()
    } else {
        format!(
            "{} body cells · {} polygons · {}",
            status.body_parts_cell_count, status.body_parts_polygon_count, cell_size
        )
    };

    h_flex()
        .w_full()
        .h(gpui::px(26.0))
        .px_2()
        .items_center()
        .gap_1p5()
        .bg(colors.editor_background.opacity(0.45))
        .border_b_1()
        .border_color(colors.border_variant)
        .child(
            Icon::new(IconName::Box)
                .size(IconSize::XSmall)
                .color(Color::Created),
        )
        .child(
            Label::new(model)
                .size(LabelSize::XSmall)
                .color(Color::Muted),
        )
        .child(div().flex_1())
        .child(
            Label::new(summary)
                .size(LabelSize::XSmall)
                .color(Color::Created),
        )
}

fn detection_row(
    detection: &DetectionInfo,
    expanded: bool,
    freshness: Freshness,
    phantoms: Option<&[KeypointInfo]>,
    colors: &theme::ThemeColors,
    panel: Entity<DetectionPanel>,
) -> impl IntoElement {
    let dot_color = detection_render::confidence_dot_color(detection.confidence);
    let det_id = detection.detection_id.clone();
    let det_id_toggle = detection.detection_id.clone();
    let has_keypoints = !detection.keypoints.is_empty();
    let has_phantoms = phantoms.map_or(false, |p| !p.is_empty());
    let border_alpha = freshness.border_alpha();

    v_flex()
        .w_full()
        .when(border_alpha > 0.0, |el| {
            el.border_l_2()
                .border_color(gpui::hsla(0.56, 0.85, 0.52, border_alpha))
        })
        .child(
            h_flex()
                .w_full()
                .h(gpui::px(26.0))
                .px_2()
                .items_center()
                .gap_1p5()
                .hover(|d| d.bg(colors.element_hover))
                .cursor_pointer()
                .child(
                    ui::IconButton::new(
                        format!("expand-det-{}", det_id),
                        if expanded {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
                        },
                    )
                    .icon_size(IconSize::XSmall)
                    .icon_color(Color::Muted)
                    .on_click({
                        let panel = panel.clone();
                        let toggle_id = det_id_toggle.clone();
                        move |_, _, cx| {
                            panel.update(cx, |this, cx| {
                                this.list_state.toggle_expanded(toggle_id.clone());
                                cx.notify();
                            });
                        }
                    }),
                )
                .child(
                    Icon::new(IconName::SquareDot)
                        .size(IconSize::XSmall)
                        .color(dot_color),
                )
                .child(
                    Label::new(detection.class_label.clone())
                        .size(LabelSize::Small)
                        .color(Color::Default),
                )
                .child(div().flex_1())
                .when(has_keypoints, |el| {
                    el.child(
                        Label::new(format!("{} kpts", detection.keypoints.len()))
                            .size(LabelSize::XSmall)
                            .color(Color::Muted),
                    )
                })
                .child(detection_render::confidence_bar(detection.confidence, 42.0)),
        )
        .when(expanded && (has_keypoints || has_phantoms), |el| {
            el.child(detection_render::render_keypoints_list(
                &detection.keypoints,
                phantoms,
                colors,
            ))
        })
}

// ── Classes tab ─────────────────────────────────

pub(crate) fn render_classes_tab(
    grouped: &BTreeMap<String, Vec<DetectionInfo>>,
    class_visibility: &mut HashMap<String, bool>,
    editor: Entity<EditorSurface>,
    colors: &theme::ThemeColors,
) -> impl IntoElement {
    v_flex()
        .flex_1()
        .overflow_hidden()
        .when(grouped.is_empty(), |el| {
            el.child(
                v_flex().p_2().child(
                    Label::new("Sin clases detectadas")
                        .size(LabelSize::Small)
                        .color(Color::Muted),
                ),
            )
        })
        .when(!grouped.is_empty(), |el| {
            el.child(v_flex().children(grouped.iter().map(|(class_label, dets)| {
                let visible = class_visibility.get(class_label).copied().unwrap_or(true);

                let toggle_editor = editor.clone();
                let toggle_class = class_label.clone();
                let toggle_visible = !visible;

                h_flex()
                    .w_full()
                    .h(gpui::px(26.0))
                    .px_2()
                    .items_center()
                    .gap_1p5()
                    .hover(|d| d.bg(colors.element_hover))
                    .cursor_pointer()
                    .child(
                        ui::IconButton::new(
                            format!("class-vis-{}", class_label),
                            if visible {
                                IconName::Eye
                            } else {
                                IconName::EyeOff
                            },
                        )
                        .icon_size(IconSize::XSmall)
                        .icon_color(if visible {
                            Color::Created
                        } else {
                            Color::Disabled
                        })
                        .on_click(move |_, _, cx| {
                            toggle_editor.update(cx, |editor, cx| {
                                editor.toggle_class_visibility(&toggle_class, toggle_visible, cx);
                            });
                        }),
                    )
                    .child(
                        Label::new(class_label.clone())
                            .size(LabelSize::Small)
                            .color(if visible {
                                Color::Default
                            } else {
                                Color::Muted
                            }),
                    )
                    .child(div().flex_1())
                    .child(
                        Label::new(dets.len().to_string())
                            .size(LabelSize::XSmall)
                            .color(Color::Muted),
                    )
            })))
        })
}

// ── Focus tab ───────────────────────────────────

pub(crate) fn render_focus_tab(
    _colors: &theme::ThemeColors,
    focus_dim_active: bool,
    editor: Entity<EditorSurface>,
    cx: &mut gpui::Context<DetectionPanel>,
) -> impl IntoElement {
    let (dim_opacity, dim_color) = editor.read(cx).focus_dim_display(cx);
    let opacity_pct = (dim_opacity * 100.0) as u32;
    let swatch_hsla = parse_grid_color(&dim_color)
        .map(|[r, g, b, a]| r8_to_hsla(r, g, b, a))
        .unwrap_or_else(|| gpui::hsla(0.0, 0.0, 0.0, 1.0));
    let focus_editor = editor.clone();
    let button_label = if focus_dim_active {
        "Desactivar modo foco"
    } else {
        "Activar modo foco"
    };
    v_flex()
        .flex_1()
        .p_2()
        .gap_1()
        .child(
            Label::new("Oscurece celdas sin detecciones")
                .size(LabelSize::Small)
                .color(Color::Muted),
        )
        .child(
            ui::Button::new("focus-grid-dim", button_label)
                .label_size(LabelSize::Small)
                .color(if focus_dim_active {
                    Color::Created
                } else {
                    Color::Default
                })
                .on_click(move |_, _, cx| {
                    focus_editor.update(cx, |editor, cx| {
                        editor.toggle_focus_dim(cx);
                    });
                }),
        )
        .child(
            h_flex()
                .gap_1p5()
                .items_center()
                .child(
                    div()
                        .w(gpui::px(10.0))
                        .h(gpui::px(10.0))
                        .rounded_sm()
                        .bg(swatch_hsla)
                        .border_1()
                        .border_color(gpui::hsla(1.0, 1.0, 1.0, 0.12)),
                )
                .child(
                    Label::new(format!("Velo al {opacity_pct}%", ))
                        .size(LabelSize::XSmall)
                        .color(if focus_dim_active {
                            Color::Created
                        } else {
                            Color::Muted
                        }),
                ),
        )
        .child(
            Label::new(if focus_dim_active {
                "Las celdas sin bounding boxes se atenuan; las que contienen detecciones quedan intactas."
            } else {
                "Activalo para que las celdas con detecciones resalten sobre el resto."
            })
                .size(LabelSize::XSmall)
                .color(if focus_dim_active {
                    Color::Created
                } else {
                    Color::Disabled
                }),
        )
}

// ── Helpers ─────────────────────────────────────

pub(crate) fn group_by_class(detections: &[DetectionInfo]) -> BTreeMap<String, Vec<DetectionInfo>> {
    let mut map: BTreeMap<String, Vec<DetectionInfo>> = BTreeMap::new();
    for det in detections {
        map.entry(det.class_label.clone())
            .or_default()
            .push(det.clone());
    }
    map
}
