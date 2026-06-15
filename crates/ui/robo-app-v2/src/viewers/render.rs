use std::sync::Arc;

use gpui::*;
use robo_config::parse_grid_color;
use robo_contracts::{
    CanvasLayer, ImagePoint, OverlayPrimitive, Rgba as ContractRgba, StrokeStyle,
};
use robo_overlay_canvas::{
    BodyPartCellRender, CanvasParams, CellCoord, OverlayState, overlay_canvas, r8_to_hsla,
};
use ui::prelude::*;
use ui::{Label, LabelSize};

use crate::stream_session::{DetectionInfo, KeypointInfo, StreamRunState, StreamSnapshot};

use super::Viewer;

fn empty_title(state: StreamRunState) -> &'static str {
    match state {
        StreamRunState::Missing => "No stream",
        StreamRunState::Configured => "Stream configured",
        StreamRunState::Starting => "Connecting",
        StreamRunState::Live => "Waiting for frame",
        StreamRunState::Stopping => "Stopping",
        StreamRunState::Error => "Stream error",
    }
}

impl Viewer {
    pub(crate) fn render_content(
        &mut self,
        snapshot: StreamSnapshot,
        window: &mut Window,
        colors: &theme::ThemeColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if let Some(ref frame) = snapshot.latest_frame {
            self.frame_cache.swap(Arc::clone(frame), window);

            self.update_overlay_source_size(snapshot.frame_size);

            if snapshot.state == crate::stream_session::StreamRunState::Live
                && self.stream_went_live_at.is_none()
            {
                self.stream_went_live_at = Some(std::time::Instant::now());
            }
            if snapshot.state != crate::stream_session::StreamRunState::Live {
                self.stream_went_live_at = None;
            }

            let flash_opacity = self.stream_went_live_at.map_or(0.0, |t| {
                let elapsed = t.elapsed().as_secs_f32();
                if elapsed < 0.5 {
                    ((1.0 - elapsed / 0.5) * 0.6).max(0.0)
                } else {
                    0.0
                }
            });

            self.overlay_state.layers = snapshot.canvas_layers.clone();
            let scene_mask = snapshot.scene_mask.clone();
            let body_parts_mask = snapshot.body_parts_mask.clone();

            let overlay_opacity = self.overlay_controller.fade.opacity;
            let show_grid = self.grid_controller.show;
            let show_focus_zones = self.focus_zones_controller.show;
            let show_layers = self.layers_controller.show;
            let focus_zones_opacity = self.focus_zones_controller.fade.opacity;
            let overlay_state = self.overlay_state.clone();
            let grid_opacity = self.grid_controller.fade.opacity;
            let hover_position = self.hover_position;
            let show_focus_dim = self.focus_dim_controller.show;
            let focus_dim_opacity = self.focus_dim_controller.fade.opacity;
            let focus_dim_base_alpha = self.overlay_config.focus_dim_opacity;
            let focus_dim_color = parse_grid_color(&self.overlay_config.focus_dim_color)
                .map(|[r, g, b, a]| r8_to_hsla(r, g, b, a))
                .unwrap_or_else(|| hsla(0.0, 0.0, 0.0, 1.0));
            let thermal_pose_opacity = self.thermal_pose_controller.fade.opacity;
            let thermal_pose_layer = thermal_pose_layer(&snapshot, thermal_pose_opacity);
            let thermal_pose_dim_opacity = if thermal_pose_opacity > 0.0 {
                0.35 * thermal_pose_opacity
            } else {
                0.0
            };
            let anon_opacity = self.anon_controller.fade.opacity;
            let anon_layer = if anon_opacity > 0.0 {
                anon_privacy_layer(&snapshot, anon_opacity)
            } else {
                None
            };

            let flash_layer = if flash_opacity > 0.0 {
                Some(CanvasLayer {
                    id: "stream-flash".into(),
                    label: "Stream start flash".into(),
                    visible: true,
                    primitives: vec![OverlayPrimitive::Rect {
                        id: "flash-rect".into(),
                        rect: robo_contracts::ImageRect {
                            min: ImagePoint { x: 0.0, y: 0.0 },
                            max: ImagePoint { x: 1.0, y: 1.0 },
                        },
                        stroke: StrokeStyle {
                            color: ContractRgba { r: 0, g: 0, b: 0, a: 0 },
                            width_px: 0.0,
                        },
                        fill: Some(robo_contracts::FillStyle {
                            color: ContractRgba {
                                r: 255,
                                g: 255,
                                b: 255,
                                a: (255.0 * flash_opacity).round() as u8,
                            },
                        }),
                    }],
                })
            } else {
                None
            };

            let cells_with_detections = cells_for_detections(
                &snapshot.detections,
                snapshot.frame_size,
                overlay_state.grid.spatial.cell_size,
                show_focus_dim && focus_dim_opacity > 0.0,
            );
            let body_part_cells = body_part_render_cells(&snapshot);
            let body_parts_opacity = if snapshot.body_parts_active {
                snapshot.body_parts_opacity
            } else {
                0.0
            };

            let overlay = Self::overlay_div(
                &overlay_state,
                CanvasParams {
                    show_grid,
                    grid_opacity,
                    show_focus_zones,
                    focus_zones_opacity,
                    show_layers,
                    hover_position,
                    show_focus_dim,
                    focus_dim_opacity,
                    focus_dim_base_alpha,
                    focus_dim_color,
                    cells_with_detections,
                    body_part_cells,
                    body_parts_opacity,
                    thermal_pose_layer,
                    thermal_pose_dim_opacity,
                    anon_layer,
                    flash_layer,
                },
                overlay_opacity,
                cx,
            );

            let image = match self.zoom {
                super::ViewerZoom::Fit => div()
                    .size_full()
                    .relative()
                    .bg(gpui::black())
                    .child(
                        img(Arc::clone(frame))
                            .size_full()
                            .object_fit(gpui::ObjectFit::Contain)
                            .id("stream-preview"),
                    )
                    .when_some(scene_mask.clone(), |el, mask| {
                        el.child(mask_image(mask, "scene-mask"))
                    })
                    .when_some(body_parts_mask.clone(), |el, mask| {
                        el.child(mask_image(mask, "body-parts-mask"))
                    })
                    .child(overlay)
                    .into_any_element(),
                super::ViewerZoom::Scale(scale) => {
                    let (width, height) = snapshot.frame_size.unwrap_or((640, 480));

                    let scaled_w = px(width as f32 * scale);
                    let scaled_h = px(height as f32 * scale);

                    let image_layer = div()
                        .relative()
                        .w(scaled_w)
                        .h(scaled_h)
                        .child(
                            img(Arc::clone(frame))
                                .size_full()
                                .object_fit(gpui::ObjectFit::Contain)
                                .id("stream-preview"),
                        )
                        .when_some(scene_mask.clone(), |el, mask| {
                            el.child(mask_image(mask, "scene-mask"))
                        })
                        .when_some(body_parts_mask.clone(), |el, mask| {
                            el.child(mask_image(mask, "body-parts-mask"))
                        })
                        .child(overlay);

                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .overflow_hidden()
                        .child(image_layer)
                        .into_any_element()
                }
            };

            return div()
                .size_full()
                .relative()
                .bg(gpui::black())
                .child(image)
                .into_any_element();
        }

        self.frame_cache.drop_all(window);

        div()
            .size_full()
            .bg(colors.background)
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .child(
                        Label::new(empty_title(snapshot.state))
                            .size(LabelSize::Large)
                            .color(Color::Disabled),
                    )
                    .child(Label::new(snapshot.message).size(LabelSize::Small).color(
                        if snapshot.state == StreamRunState::Error {
                            Color::Warning
                        } else {
                            Color::Muted
                        },
                    )),
            )
            .into_any_element()
    }

    fn overlay_div(
        overlay_state: &OverlayState,
        canvas_params: CanvasParams,
        overlay_opacity: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .bottom_0()
            .opacity(overlay_opacity)
            .on_mouse_move(
                cx.listener(move |this: &mut Viewer, ev: &MouseMoveEvent, _, cx| {
                    this.hover_position = Some(ev.position);
                    cx.notify();
                }),
            )
            .child(overlay_canvas(overlay_state, canvas_params))
    }
}

// ── Detection → grid-cell mapping ──────────────
// Converts detection bounding boxes into the set of grid cells they occupy.
// Called per frame when focus-dim is active. Extracted from render_content
// when the closure grew past Fowler's readability threshold.

fn cells_for_detections(
    detections: &[DetectionInfo],
    frame_size: Option<(u32, u32)>,
    cell_size: u32,
    active: bool,
) -> Vec<CellCoord> {
    if !active {
        return Vec::new();
    }
    let (sw, sh) = match frame_size {
        Some(size) => size,
        None => return Vec::new(),
    };
    let cs = cell_size as f32;
    let sw_f = sw as f32;
    let sh_f = sh as f32;
    detections
        .iter()
        .flat_map(|det| {
            let c0 = (det.bbox.min.x * sw_f / cs).floor().max(0.0) as u32;
            let c1 = ((det.bbox.max.x * sw_f / cs).ceil() - 1.0).max(0.0) as u32;
            let r0 = (det.bbox.min.y * sh_f / cs).floor().max(0.0) as u32;
            let r1 = ((det.bbox.max.y * sh_f / cs).ceil() - 1.0).max(0.0) as u32;
            (c0..=c1).flat_map(move |col| (r0..=r1).map(move |row| (col, row)))
        })
        .collect()
}

fn body_part_render_cells(snapshot: &StreamSnapshot) -> Vec<BodyPartCellRender> {
    if !snapshot.body_parts_active {
        return Vec::new();
    }
    snapshot
        .body_part_cells
        .iter()
        .map(|cell| {
            let [r, g, b, a] = cell.color;
            BodyPartCellRender {
                col: cell.col,
                row: cell.row,
                cell_size_px: cell.cell_size_px,
                color: r8_to_hsla(r, g, b, a),
            }
        })
        .collect()
}

const THERMAL_POSE_MIN_CONFIDENCE: f32 = 0.20;
const THERMAL_MARKER_GRAY: u8 = 220;
const THERMAL_DONUT_GRAY: u8 = 150;

fn thermal_pose_layer(snapshot: &StreamSnapshot, opacity: f32) -> Option<CanvasLayer> {
    if opacity <= 0.0 {
        return None;
    }

    let (frame_w, frame_h) = snapshot.frame_size?;
    if frame_w == 0 || frame_h == 0 {
        return None;
    }

    let mut primitives = Vec::new();
    let scale = frame_annotation_scale(frame_h);
    for (pose_idx, detection) in snapshot
        .detections
        .iter()
        .filter(|det| !det.keypoints.is_empty())
        .enumerate()
    {
        let pose = ThermalPose::new(detection, frame_w, frame_h);
        draw_torso_triangle(&pose, pose_idx, scale, opacity, &mut primitives);
        draw_thermal_markers(&pose, pose_idx, scale, opacity, &mut primitives);
    }

    (!primitives.is_empty()).then(|| CanvasLayer {
        id: "thermal-pose-keypoints".into(),
        label: "Thermal pose keypoints".into(),
        visible: true,
        primitives,
    })
}

// ── Anonymization / privacy mode ─────────────────

const ANON_BG_ALPHA: f32 = 0.92;
const ANON_FILL_ALPHA: f32 = 0.55;
const ANON_LINE_ALPHA: f32 = 0.75;

fn anon_color(r: u8, g: u8, b: u8, alpha: f32) -> ContractRgba {
    ContractRgba {
        r,
        g,
        b,
        a: (255.0 * alpha.clamp(0.0, 1.0)).round() as u8,
    }
}

fn anon_privacy_layer(snapshot: &StreamSnapshot, opacity: f32) -> Option<CanvasLayer> {
    if opacity <= 0.0 {
        return None;
    }

    let (frame_w, frame_h) = snapshot.frame_size?;
    if frame_w == 0 || frame_h == 0 {
        return None;
    }

    let _fw = frame_w as f32;
    let _fh = frame_h as f32;

    let mut primitives = Vec::new();

    // full-frame black background for anonymization
    primitives.push(OverlayPrimitive::Rect {
        id: "anon-bg".into(),
        rect: robo_contracts::ImageRect {
            min: ImagePoint { x: 0.0, y: 0.0 },
            max: ImagePoint { x: 1.0, y: 1.0 },
        },
        stroke: StrokeStyle {
            color: ContractRgba { r: 0, g: 0, b: 0, a: 0 },
            width_px: 0.0,
        },
        fill: Some(robo_contracts::FillStyle {
            color: ContractRgba {
                r: 8,
                g: 8,
                b: 12,
                a: (255.0 * ANON_BG_ALPHA * opacity).round() as u8,
            },
        }),
    });

    let line_stroke = StrokeStyle {
        color: anon_color(255, 160, 80, ANON_LINE_ALPHA * opacity),
        width_px: 1.2,
    };

    let joint_fill = robo_contracts::FillStyle {
        color: anon_color(255, 140, 40, ANON_FILL_ALPHA * opacity),
    };

    let skin_fill = robo_contracts::FillStyle {
        color: anon_color(255, 100, 30, ANON_FILL_ALPHA * opacity),
    };

    // COCO skeleton edges
    let edges: &[(&str, &str)] = &[
        ("nose", "left_eye"), ("nose", "right_eye"),
        ("left_eye", "left_ear"), ("right_eye", "right_ear"),
        ("left_shoulder", "right_shoulder"),
        ("left_shoulder", "left_elbow"), ("right_shoulder", "right_elbow"),
        ("left_elbow", "left_wrist"), ("right_elbow", "right_wrist"),
        ("left_shoulder", "left_hip"), ("right_shoulder", "right_hip"),
        ("left_hip", "right_hip"),
        ("left_hip", "left_knee"), ("right_hip", "right_knee"),
        ("left_knee", "left_ankle"), ("right_knee", "right_ankle"),
    ];

    for (det_idx, detection) in snapshot
        .detections
        .iter()
        .filter(|d| !d.keypoints.is_empty())
        .enumerate()
    {
        // build keypoint map
        let kps: std::collections::HashMap<&str, ImagePoint> = detection
            .keypoints
            .iter()
            .filter(|kp| kp.confidence > 0.15 && (kp.x > 0.0 || kp.y > 0.0))
            .map(|kp| (kp.label.as_str(), ImagePoint::new_normalized(kp.x, kp.y).clamp01()))
            .collect();

        if kps.is_empty() {
            continue;
        }

        let get = |name: &str| -> Option<ImagePoint> { kps.get(name).copied() };

        // ── Skeleton lines ──
        for &(a, b) in edges {
            if let (Some(pa), Some(pb)) = (get(a), get(b)) {
                primitives.push(OverlayPrimitive::Polyline {
                    id: format!("anon-{det_idx}-skel-{a}-{b}"),
                    points: vec![pa, pb],
                    closed: false,
                    stroke: line_stroke.clone(),
                });
            }
        }

        // ── Tron face wireframe polygon ──
        if let (Some(nose), Some(leye), Some(reye)) = (get("nose"), get("left_eye"), get("right_eye")) {
            let head_top = ImagePoint::new_normalized(
                nose.x,
                (nose.y - (nose.y - ((leye.y + reye.y) / 2.0)) * 0.6).max(0.0),
            ).clamp01();
            let lear = get("left_ear").unwrap_or(leye);
            let rear = get("right_ear").unwrap_or(reye);

            let face_ring = vec![rear, reye, nose, leye, lear, head_top];

            let tron_cyan = anon_color(40, 200, 240, ANON_LINE_ALPHA * 1.05 * opacity);
            let tron_stroke = StrokeStyle {
                color: tron_cyan,
                width_px: 1.6,
            };

            primitives.push(OverlayPrimitive::Polygon {
                id: format!("anon-{det_idx}-face-outer"),
                points: face_ring.clone(),
                stroke: tron_stroke.clone(),
                fill: None,
            });

            let cx = face_ring.iter().map(|p| p.x).sum::<f32>() / face_ring.len() as f32;
            let cy = face_ring.iter().map(|p| p.y).sum::<f32>() / face_ring.len() as f32;
            let inner: Vec<_> = face_ring.iter().map(|p| {
                ImagePoint::new_normalized(
                    (p.x + (cx - p.x) * 0.18).clamp(0.0, 1.0),
                    (p.y + (cy - p.y) * 0.18).clamp(0.0, 1.0),
                )
            }).collect();
            let tron_inner = StrokeStyle {
                color: anon_color(20, 100, 140, ANON_LINE_ALPHA * 0.5 * opacity),
                width_px: 0.7,
            };
            primitives.push(OverlayPrimitive::Polygon {
                id: format!("anon-{det_idx}-face-inner"),
                points: inner,
                stroke: tron_inner,
                fill: None,
            });
        }

        // ── Torso triangle ──
        if let (Some(lsh), Some(rsh)) = (get("left_shoulder"), get("right_shoulder")) {
            let hip_mid = match (get("left_hip"), get("right_hip")) {
                (Some(lh), Some(rh)) => ImagePoint::new_normalized((lh.x + rh.x) / 2.0, (lh.y + rh.y) / 2.0).clamp01(),
                _ => {
                    let ky = lsh.y.max(rsh.y);
                    let dy = (ky - ((lsh.y + rsh.y) / 2.0)) * 1.8;
                    ImagePoint::new_normalized((lsh.x + rsh.x) / 2.0, (ky + dy).min(1.0)).clamp01()
                }
            };
            primitives.push(OverlayPrimitive::Polygon {
                id: format!("anon-{det_idx}-torso"),
                points: vec![lsh, rsh, hip_mid],
                stroke: line_stroke.clone(),
                fill: Some(skin_fill.clone()),
            });

            // ── Arm triangles ──
            for (side_sh, side_elb_name, side_wri_name, _sign) in [
                ("left_shoulder", "left_elbow", "left_wrist", -1.0f32),
                ("right_shoulder", "right_elbow", "right_wrist", 1.0),
            ] {
                if let (Some(sh), Some(elb), Some(wri)) = (get(side_sh), get(side_elb_name), get(side_wri_name)) {
                    primitives.push(OverlayPrimitive::Polygon {
                        id: format!("anon-{det_idx}-arm-{side_elb_name}"),
                        points: vec![sh, elb, wri],
                        stroke: line_stroke.clone(),
                        fill: Some(joint_fill.clone()),
                    });
                }
            }

            // ── Leg triangles ──
            let lhip = get("left_hip").or(Some(lsh));
            let rhip = get("right_hip").or(Some(rsh));
            for (side_hip, side_knee_name, side_ankle_name) in [
                ("left_hip", "left_knee", "left_ankle"),
                ("right_hip", "right_knee", "right_ankle"),
            ] {
                let hip = if side_hip == "left_hip" { lhip } else { rhip };
                if let (Some(hip_pt), Some(knee), Some(ankle)) = (hip, get(side_knee_name), get(side_ankle_name)) {
                    primitives.push(OverlayPrimitive::Polygon {
                        id: format!("anon-{det_idx}-leg-{side_knee_name}"),
                        points: vec![hip_pt, knee, ankle],
                        stroke: line_stroke.clone(),
                        fill: Some(joint_fill.clone()),
                    });
                }
            }

            // ── Extremity triangles (hands/feet) ──
            let ext_fill = robo_contracts::FillStyle {
                color: anon_color(255, 200, 90, ANON_FILL_ALPHA * 0.7 * opacity),
            };
            let ext_stroke = StrokeStyle {
                color: anon_color(255, 180, 60, ANON_LINE_ALPHA * opacity),
                width_px: 1.0,
            };

            for (wrist_name, elbow_name) in [
                ("left_wrist", "left_elbow"),
                ("right_wrist", "right_elbow"),
            ] {
                if let (Some(wri), Some(elb)) = (get(wrist_name), get(elbow_name)) {
                    let ddx = wri.x - elb.x;
                    let ddy = wri.y - elb.y;
                    let len = (ddx * ddx + ddy * ddy).sqrt().max(0.001);
                    let dx = (ddx / len) * 0.040;
                    let dy = (ddy / len) * 0.040;
                    let perp_x = -dy * 0.40;
                    let perp_y = dx * 0.40;
                    let apex = wri;
                    let a = ImagePoint::new_normalized(
                        (wri.x + dx + perp_x).clamp(0.0, 1.0),
                        (wri.y + dy + perp_y).clamp(0.0, 1.0),
                    );
                    let b = ImagePoint::new_normalized(
                        (wri.x + dx - perp_x).clamp(0.0, 1.0),
                        (wri.y + dy - perp_y).clamp(0.0, 1.0),
                    );
                    primitives.push(OverlayPrimitive::Polygon {
                        id: format!("anon-{det_idx}-hand-{wrist_name}"),
                        points: vec![a, b, apex],
                        stroke: ext_stroke.clone(),
                        fill: Some(ext_fill.clone()),
                    });
                }
            }

            for (ankle_name, knee_name) in [
                ("left_ankle", "left_knee"),
                ("right_ankle", "right_knee"),
            ] {
                if let (Some(ank), Some(knee)) = (get(ankle_name), get(knee_name)) {
                    let ddx = ank.x - knee.x;
                    let ddy = ank.y - knee.y;
                    let len = (ddx * ddx + ddy * ddy).sqrt().max(0.001);
                    let dx = (ddx / len) * 0.040;
                    let dy = (ddy / len) * 0.040;
                    let perp_x = -dy * 0.40;
                    let perp_y = dx * 0.40;
                    let apex = ank;
                    let a = ImagePoint::new_normalized(
                        (ank.x + dx + perp_x).clamp(0.0, 1.0),
                        (ank.y + dy + perp_y).clamp(0.0, 1.0),
                    );
                    let b = ImagePoint::new_normalized(
                        (ank.x + dx - perp_x).clamp(0.0, 1.0),
                        (ank.y + dy - perp_y).clamp(0.0, 1.0),
                    );
                    primitives.push(OverlayPrimitive::Polygon {
                        id: format!("anon-{det_idx}-foot-{ankle_name}"),
                        points: vec![a, b, apex],
                        stroke: ext_stroke.clone(),
                        fill: Some(ext_fill.clone()),
                    });
                }
            }
        }
        let joint_color = anon_color(255, 220, 120, ANON_LINE_ALPHA * opacity);
        for kp in detection.keypoints.iter().filter(|k| k.confidence > 0.15) {
            primitives.push(OverlayPrimitive::Point {
                id: format!("anon-{det_idx}-jp-{}", kp.label),
                point: ImagePoint::new_normalized(kp.x, kp.y).clamp01(),
                radius_px: 2.5,
                fill: robo_contracts::FillStyle { color: joint_color },
            });
        }
    }

    (!primitives.is_empty()).then(|| CanvasLayer {
        id: "anon-privacy".into(),
        label: "Privacy anonymization".into(),
        visible: true,
        primitives,
    })
}

fn frame_annotation_scale(frame_height: u32) -> f32 {
    ((frame_height.max(1) as f32 / 480.0).clamp(0.65, 2.5)).max(0.01)
}

struct ThermalPose<'a> {
    detection: &'a DetectionInfo,
    frame_w: u32,
    frame_h: u32,
}

impl<'a> ThermalPose<'a> {
    fn new(detection: &'a DetectionInfo, frame_w: u32, frame_h: u32) -> Self {
        Self {
            detection,
            frame_w,
            frame_h,
        }
    }

    fn point(&self, name: &str) -> Option<ImagePoint> {
        self.detection
            .keypoints
            .iter()
            .find(|kp| normalized_keypoint_label(&kp.label) == name)
            .and_then(visible_keypoint)
    }

    fn torso_center(&self) -> Option<ImagePoint> {
        let mut candidates = [
            self.point("left_shoulder"),
            self.point("right_shoulder"),
            self.point("left_hip"),
            self.point("right_hip"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();

        if candidates.len() < 2 {
            candidates = self
                .detection
                .keypoints
                .iter()
                .filter_map(visible_keypoint)
                .collect();
        }
        if candidates.is_empty() {
            return None;
        }

        let (sx, sy) = candidates
            .iter()
            .fold((0.0, 0.0), |(sx, sy), point| (sx + point.x, sy + point.y));
        let n = candidates.len() as f32;
        Some(ImagePoint::new_normalized(sx / n, sy / n).clamp01())
    }
}

fn visible_keypoint(kp: &KeypointInfo) -> Option<ImagePoint> {
    if kp.confidence < THERMAL_POSE_MIN_CONFIDENCE {
        return None;
    }
    if kp.x <= 0.0 && kp.y <= 0.0 {
        return None;
    }
    Some(ImagePoint::new_normalized(kp.x, kp.y).clamp01())
}

fn normalized_keypoint_label(label: &str) -> String {
    label.trim().to_ascii_lowercase().replace(' ', "_")
}

fn draw_torso_triangle(
    pose: &ThermalPose<'_>,
    pose_idx: usize,
    scale: f32,
    opacity: f32,
    primitives: &mut Vec<OverlayPrimitive>,
) {
    let (Some(left_shoulder), Some(right_shoulder), Some(left_hip), Some(right_hip)) = (
        pose.point("left_shoulder"),
        pose.point("right_shoulder"),
        pose.point("left_hip"),
        pose.point("right_hip"),
    ) else {
        return;
    };

    let hip_mid = ImagePoint::new_normalized(
        (left_hip.x + right_hip.x) / 2.0,
        (left_hip.y + right_hip.y) / 2.0,
    )
    .clamp01();
    primitives.push(OverlayPrimitive::Polyline {
        id: format!("thermal-pose-{pose_idx}-torso"),
        points: vec![left_shoulder, right_shoulder, hip_mid],
        closed: true,
        stroke: StrokeStyle {
            color: gray_rgba(THERMAL_MARKER_GRAY, 0.86 * opacity),
            width_px: (1.6 * scale).max(1.0),
        },
    });
}

fn draw_thermal_markers(
    pose: &ThermalPose<'_>,
    pose_idx: usize,
    scale: f32,
    opacity: f32,
    primitives: &mut Vec<OverlayPrimitive>,
) {
    let coordinate_keypoints = [
        "left_shoulder",
        "right_shoulder",
        "left_wrist",
        "right_wrist",
        "left_ankle",
        "right_ankle",
    ];
    for name in [
        "nose",
        "left_shoulder",
        "right_shoulder",
        "left_wrist",
        "right_wrist",
        "left_ankle",
        "right_ankle",
    ] {
        let Some(point) = pose.point(name) else {
            continue;
        };
        push_cross_marker(pose, pose_idx, name, point, scale, opacity, primitives);
        if coordinate_keypoints.contains(&name) {
            push_coordinate_label(pose, pose_idx, name, point, opacity, primitives);
        }
    }

    if let Some(torso) = pose.torso_center() {
        push_cross_marker(pose, pose_idx, "torso", torso, scale, opacity, primitives);
    }

    for name in ["left_elbow", "right_elbow", "left_knee", "right_knee"] {
        let Some(point) = pose.point(name) else {
            continue;
        };
        push_donut_marker(pose, pose_idx, name, point, scale, opacity, primitives);
    }
}

fn push_cross_marker(
    pose: &ThermalPose<'_>,
    pose_idx: usize,
    name: &str,
    point: ImagePoint,
    scale: f32,
    opacity: f32,
    primitives: &mut Vec<OverlayPrimitive>,
) {
    let size = (5.5 * scale).max(4.0);
    let dx = size / pose.frame_w.max(1) as f32;
    let dy = size / pose.frame_h.max(1) as f32;
    let color = gray_rgba(THERMAL_MARKER_GRAY, 0.92 * opacity);
    let stroke = StrokeStyle {
        color,
        width_px: scale.max(1.0),
    };
    primitives.push(OverlayPrimitive::Polyline {
        id: format!("thermal-pose-{pose_idx}-{name}-cross-a"),
        points: vec![
            ImagePoint::new_normalized(point.x - dx, point.y - dy).clamp01(),
            ImagePoint::new_normalized(point.x + dx, point.y + dy).clamp01(),
        ],
        closed: false,
        stroke: stroke.clone(),
    });
    primitives.push(OverlayPrimitive::Polyline {
        id: format!("thermal-pose-{pose_idx}-{name}-cross-b"),
        points: vec![
            ImagePoint::new_normalized(point.x - dx, point.y + dy).clamp01(),
            ImagePoint::new_normalized(point.x + dx, point.y - dy).clamp01(),
        ],
        closed: false,
        stroke,
    });
}

fn push_donut_marker(
    pose: &ThermalPose<'_>,
    pose_idx: usize,
    name: &str,
    point: ImagePoint,
    scale: f32,
    opacity: f32,
    primitives: &mut Vec<OverlayPrimitive>,
) {
    primitives.push(OverlayPrimitive::Polyline {
        id: format!("thermal-pose-{pose_idx}-{name}-donut"),
        points: circle_points(point, (4.5 * scale).max(3.0), pose.frame_w, pose.frame_h),
        closed: true,
        stroke: StrokeStyle {
            color: gray_rgba(THERMAL_DONUT_GRAY, 0.54 * opacity),
            width_px: (1.8 * scale).max(1.0),
        },
    });
}

fn push_coordinate_label(
    pose: &ThermalPose<'_>,
    pose_idx: usize,
    name: &str,
    point: ImagePoint,
    opacity: f32,
    primitives: &mut Vec<OverlayPrimitive>,
) {
    let x = (point.x * pose.frame_w as f32).round() as u32;
    let y = (point.y * pose.frame_h as f32).round() as u32;
    primitives.push(OverlayPrimitive::Label {
        id: format!("thermal-pose-{pose_idx}-{name}-coord"),
        anchor: ImagePoint::new_normalized(point.x + 0.012, point.y - 0.012).clamp01(),
        text: format!("x: {x} y: {y}"),
        color: gray_rgba(THERMAL_MARKER_GRAY, 0.92 * opacity),
    });
}

fn circle_points(
    center: ImagePoint,
    radius_px: f32,
    frame_w: u32,
    frame_h: u32,
) -> Vec<ImagePoint> {
    let segments = 18;
    (0..segments)
        .map(|idx| {
            let theta = (idx as f32 / segments as f32) * std::f32::consts::TAU;
            ImagePoint::new_normalized(
                center.x + theta.cos() * radius_px / frame_w.max(1) as f32,
                center.y + theta.sin() * radius_px / frame_h.max(1) as f32,
            )
            .clamp01()
        })
        .collect()
}

fn gray_rgba(value: u8, opacity: f32) -> ContractRgba {
    ContractRgba {
        r: value,
        g: value,
        b: value,
        a: (255.0 * opacity.clamp(0.0, 1.0)).round() as u8,
    }
}

fn mask_image(mask: Arc<RenderImage>, id: &'static str) -> impl IntoElement {
    img(mask)
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .size_full()
        .object_fit(gpui::ObjectFit::Contain)
        .id(id)
}
