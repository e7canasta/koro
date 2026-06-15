// Detection rendering primitives shared between the docked panel
// and the floating immersive overlay. Fowler: "one source of truth for
// how detections look." Vernon: "bounded context for detection visuals."

use gpui::prelude::*;
use ui::prelude::*;
use ui::{Icon, IconName, IconSize, Label, LabelSize, h_flex, v_flex};

use crate::stream_session::{DetectionInfo, KeypointInfo};

pub fn confidence_dot_color(confidence: f32) -> Color {
    if confidence >= 0.7 {
        Color::Created
    } else if confidence >= 0.4 {
        Color::Modified
    } else {
        Color::Warning
    }
}

fn confidence_hsla(confidence: f32) -> gpui::Hsla {
    if confidence >= 0.7 {
        gpui::hsla(0.36, 0.72, 0.44, 0.88)
    } else if confidence >= 0.4 {
        gpui::hsla(0.125, 0.85, 0.52, 0.88)
    } else {
        gpui::hsla(0.0, 0.65, 0.55, 0.70)
    }
}

pub fn confidence_bar(confidence: f32, width: f32) -> impl IntoElement {
    let fill = confidence_hsla(confidence);
    h_flex()
        .w(gpui::px(width))
        .h(gpui::px(3.0))
        .rounded_sm()
        .bg(gpui::hsla(0.0, 0.0, 0.18, 0.4))
        .child(
            div()
                .h_full()
                .w(gpui::px(width * confidence))
                .rounded_sm()
                .bg(fill),
        )
}

pub fn render_keypoints_list(
    keypoints: &[KeypointInfo],
    phantoms: Option<&[KeypointInfo]>,
    colors: &theme::ThemeColors,
) -> impl IntoElement {
    let mut ordered: Vec<(u32, &KeypointInfo, bool)> = keypoints
        .iter()
        .map(|kp| (kp_sort_order(&kp.label), kp, false))
        .collect();
    if let Some(phantom_list) = phantoms {
        ordered.extend(
            phantom_list
                .iter()
                .map(|kp| (kp_sort_order(&kp.label), kp, true)),
        );
    }
    ordered.sort_by_key(|(ord, _, _)| *ord);

    let sections = group_into_sections(&ordered);

    v_flex()
        .bg(colors.editor_background.opacity(0.4))
        .gap_0p5()
        .children(sections.iter().filter_map(|(label, items)| {
            if items.is_empty() {
                return None;
            }
            let header = h_flex()
                .w_full()
                .h(gpui::px(18.0))
                .pl(gpui::px(38.0))
                .pr_2()
                .items_center()
                .child(
                    Label::new(*label)
                        .size(LabelSize::XSmall)
                        .color(Color::Muted),
                );
            let rows = items.iter().map(|(_, kp, is_phantom)| {
                let conf_pct = (kp.confidence * 100.0) as u32;
                let kp_color = if *is_phantom {
                    Color::Disabled
                } else {
                    confidence_dot_color(kp.confidence)
                };
                let text_color = if *is_phantom {
                    Color::Disabled
                } else {
                    Color::Default
                };
                let coord_color = if *is_phantom {
                    Color::Disabled
                } else {
                    Color::Muted
                };
                let label = if *is_phantom {
                    format!("~{}", kp.label)
                } else {
                    kp.label.clone()
                };
                h_flex()
                    .w_full()
                    .h(gpui::px(20.0))
                    .pl(gpui::px(48.0))
                    .pr_2()
                    .items_center()
                    .gap_1p5()
                    .child(Label::new(label).size(LabelSize::XSmall).color(text_color))
                    .child(div().flex_1())
                    .child(
                        Label::new(format!("{:.2}, {:.2}", kp.x, kp.y))
                            .size(LabelSize::XSmall)
                            .color(coord_color),
                    )
                    .child(
                        Label::new(format!("{}%", conf_pct))
                            .size(LabelSize::XSmall)
                            .color(kp_color),
                    )
            });
            Some(v_flex().child(header).children(rows))
        }))
}

// ── Anatomical sort order (COCO keypoints) ────

fn kp_sort_order(label: &str) -> u32 {
    match label {
        "nose" => 0,
        "left_eye" => 1,
        "right_eye" => 2,
        "left_ear" => 3,
        "right_ear" => 4,
        "left_shoulder" => 10,
        "right_shoulder" => 11,
        "left_elbow" => 20,
        "left_wrist" => 21,
        "right_elbow" => 30,
        "right_wrist" => 31,
        "left_hip" => 40,
        "right_hip" => 41,
        "left_knee" => 50,
        "left_ankle" => 51,
        "right_knee" => 60,
        "right_ankle" => 61,
        _ => 1000,
    }
}

fn group_into_sections<'a>(
    ordered: &'a [(u32, &'a KeypointInfo, bool)],
) -> Vec<(&'static str, Vec<(u32, &'a KeypointInfo, bool)>)> {
    let groups: &[(&str, &[&str])] = &[
        (
            "cabeza",
            &["nose", "left_eye", "right_eye", "left_ear", "right_ear"],
        ),
        ("brazo izq", &["left_shoulder", "left_elbow", "left_wrist"]),
        (
            "brazo der",
            &["right_shoulder", "right_elbow", "right_wrist"],
        ),
        ("cadera", &["left_hip", "right_hip"]),
        ("pierna izq", &["left_knee", "left_ankle"]),
        ("pierna der", &["right_knee", "right_ankle"]),
    ];

    let mut sections: Vec<(&str, Vec<(u32, &KeypointInfo, bool)>)> = Vec::new();
    let mut unclaimed: Vec<(u32, &KeypointInfo, bool)> = ordered.to_vec();

    for (section_label, prefixes) in groups {
        let (claimed, remaining): (Vec<_>, Vec<_>) = unclaimed
            .into_iter()
            .partition(|(_, kp, _)| prefixes.contains(&kp.label.as_str()));
        if !claimed.is_empty() {
            sections.push((section_label, claimed));
        }
        unclaimed = remaining;
    }

    if !unclaimed.is_empty() {
        sections.push(("otros", unclaimed));
    }

    sections
}

// ── Detection row (shared between panel and immersive overlay) ──

pub fn detection_list_row(
    detection: &DetectionInfo,
    _colors: &theme::ThemeColors,
    bar_width: f32,
) -> impl IntoElement {
    let dot_color = confidence_dot_color(detection.confidence);
    h_flex()
        .w_full()
        .h(gpui::px(24.0))
        .px_2()
        .items_center()
        .gap_1()
        .child(
            Icon::new(IconName::SquareDot)
                .size(IconSize::XSmall)
                .color(dot_color),
        )
        .child(
            Label::new(detection.class_label.clone())
                .size(LabelSize::XSmall)
                .color(Color::Default),
        )
        .child(div().flex_1())
        .when(!detection.keypoints.is_empty(), |el| {
            el.child(
                Label::new(format!("{} kpts", detection.keypoints.len()))
                    .size(LabelSize::XSmall)
                    .color(Color::Muted),
            )
        })
        .child(confidence_bar(detection.confidence, bar_width))
}

// ── Immersive floating overlay ─────────────────

pub fn render_immersive_overlay(
    detections: &[DetectionInfo],
    total_count: usize,
    person_count: usize,
    colors: &theme::ThemeColors,
) -> impl IntoElement {
    if detections.is_empty() {
        return div().into_any_element();
    }

    div()
        .absolute()
        .top(gpui::px(38.0))
        .right_0()
        .max_w(gpui::px(260.0))
        .bg(gpui::hsla(0.0, 0.0, 0.08, 0.88))
        .border_1()
        .border_color(gpui::hsla(1.0, 1.0, 1.0, 0.08))
        .rounded_md()
        .shadow_md()
        .overflow_hidden()
        .child(
            h_flex()
                .w_full()
                .h(gpui::px(26.0))
                .px_2()
                .items_center()
                .bg(colors.tab_bar_background.opacity(0.6))
                .border_b_1()
                .border_color(colors.border_variant)
                .child(
                    Label::new(format!("{} det — {} persona", total_count, person_count))
                        .size(LabelSize::XSmall)
                        .color(Color::Muted),
                ),
        )
        .child(
            v_flex().children(
                detections
                    .iter()
                    .map(|det| detection_list_row(det, colors, 36.0)),
            ),
        )
        .into_any_element()
}
