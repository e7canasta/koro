use gpui::App;
use gpui::{
    BorderStyle, Bounds, Corners, Edges, Font, Hsla, PathBuilder, Pixels, Point, SharedString,
    Size, TextAlign, TextRun, Window, fill as gpuifill, hsla, outline, px, quad,
};
use robo_contracts::canvas::{CanvasLayer, OverlayPrimitive};
use robo_contracts::geometry::{ImagePoint, ImageRect, ImageSize, Rgba};

use crate::color::r8_to_hsla;

const LABEL_FONT_SIZE: f32 = 11.0;
const LABEL_PAD_X: f32 = 4.0;
const LABEL_PAD_Y: f32 = 2.0;
const POINT_RADIUS_DEFAULT: f32 = 3.0;

pub(crate) struct DisplayRect {
    pub draw_w: f32,
    pub draw_h: f32,
    pub offset_x: f32,
    pub offset_y: f32,
}

pub(crate) fn compute_display_rect(bounds: Bounds<Pixels>, src: ImageSize) -> DisplayRect {
    let canvas_w = (bounds.size.width / px(1.0)).max(1.0);
    let canvas_h = (bounds.size.height / px(1.0)).max(1.0);
    let src_w = src.width as f32;
    let src_h = src.height as f32;
    let src_aspect = src_w / src_h;
    let canvas_aspect = canvas_w / canvas_h;

    if src_aspect > canvas_aspect {
        let h = canvas_h * canvas_aspect / src_aspect;
        DisplayRect {
            draw_w: canvas_w,
            draw_h: h,
            offset_x: 0.0,
            offset_y: (canvas_h - h) / 2.0,
        }
    } else {
        let w = canvas_w * src_aspect / canvas_aspect;
        DisplayRect {
            draw_w: w,
            draw_h: canvas_h,
            offset_x: (canvas_w - w) / 2.0,
            offset_y: 0.0,
        }
    }
}

pub(crate) fn norm_to_canvas(point: ImagePoint, display: &DisplayRect) -> Point<Pixels> {
    Point {
        x: px(display.offset_x + point.x * display.draw_w),
        y: px(display.offset_y + point.y * display.draw_h),
    }
}

pub(crate) fn norm_rect_to_canvas(r: ImageRect, display: &DisplayRect) -> Bounds<Pixels> {
    let min = norm_to_canvas(r.min, display);
    let max = norm_to_canvas(r.max, display);
    Bounds::new(
        Point {
            x: min.x.min(max.x),
            y: min.y.min(max.y),
        },
        Size {
            width: (max.x - min.x).abs(),
            height: (max.y - min.y).abs(),
        },
    )
}

pub(crate) fn draw_layers(
    bounds: Bounds<Pixels>,
    layers: &[CanvasLayer],
    src: ImageSize,
    window: &mut Window,
    cx: &mut App,
) {
    if src.width == 0 || src.height == 0 {
        return;
    }
    if bounds.size.width <= px(0.0) || bounds.size.height <= px(0.0) {
        return;
    }

    let display = compute_display_rect(bounds, src);

    for layer in layers {
        if !layer.visible {
            continue;
        }
        for prim in &layer.primitives {
            draw_primitive(prim, &display, window, cx);
        }
    }
}

pub(crate) fn draw_image_dim(
    bounds: Bounds<Pixels>,
    src: ImageSize,
    opacity: f32,
    window: &mut Window,
) {
    if src.width == 0 || src.height == 0 || opacity <= 0.0 {
        return;
    }
    if bounds.size.width <= px(0.0) || bounds.size.height <= px(0.0) {
        return;
    }

    let display = compute_display_rect(bounds, src);
    let image_bounds = Bounds::new(
        Point {
            x: px(display.offset_x),
            y: px(display.offset_y),
        },
        Size {
            width: px(display.draw_w),
            height: px(display.draw_h),
        },
    );
    window.paint_quad(gpuifill(
        image_bounds,
        hsla(0.0, 0.0, 0.0, opacity.clamp(0.0, 0.95)),
    ));
}

fn draw_primitive(
    prim: &OverlayPrimitive,
    display: &DisplayRect,
    window: &mut Window,
    cx: &mut App,
) {
    match prim {
        OverlayPrimitive::Rect {
            rect, stroke, fill, ..
        } => {
            let bounds = norm_rect_to_canvas(*rect, display);
            let stroke_color = to_gpui_hsla(stroke.color);

            if let Some(f) = fill {
                window.paint_quad(gpuifill(bounds, to_gpui_hsla(f.color)));
            }
            if stroke.width_px > 0.0 {
                window.paint_quad(outline(bounds, stroke_color, BorderStyle::Solid));
            }
        }
        OverlayPrimitive::Polyline {
            points,
            closed,
            stroke,
            ..
        } => {
            if points.len() < 2 {
                return;
            }
            let canvas_pts: Vec<Point<Pixels>> =
                points.iter().map(|p| norm_to_canvas(*p, display)).collect();
            if let Ok(path) = build_poly_path(&canvas_pts, *closed, stroke.width_px) {
                window.paint_path(path, to_gpui_hsla(stroke.color));
            }
        }
        OverlayPrimitive::Polygon {
            points,
            stroke,
            fill,
            ..
        } => {
            if points.len() < 2 {
                return;
            }
            let canvas_pts: Vec<Point<Pixels>> =
                points.iter().map(|p| norm_to_canvas(*p, display)).collect();

            if let Some(f) = fill {
                if let Ok(path) = build_fill_poly_path(&canvas_pts) {
                    window.paint_path(path, to_gpui_hsla(f.color));
                }
            }
            if stroke.width_px > 0.0 {
                if let Ok(path) = build_poly_path(&canvas_pts, true, stroke.width_px) {
                    window.paint_path(path, to_gpui_hsla(stroke.color));
                }
            }
        }
        OverlayPrimitive::Point {
            point: pt,
            radius_px,
            fill,
            ..
        } => {
            let center = norm_to_canvas(*pt, display);
            let r = if *radius_px <= 0.0 {
                POINT_RADIUS_DEFAULT
            } else {
                *radius_px
            };
            let rp = px(r);
            let dp = px(r * 2.0);
            window.paint_quad(quad(
                Bounds::new(
                    Point {
                        x: center.x - rp,
                        y: center.y - rp,
                    },
                    Size {
                        width: dp,
                        height: dp,
                    },
                ),
                Corners::all(rp),
                to_gpui_hsla(fill.color),
                Edges::default(),
                hsla(0.0, 0.0, 0.0, 0.0),
                BorderStyle::Solid,
            ));
        }
        OverlayPrimitive::Label {
            anchor,
            text,
            color,
            ..
        } => {
            draw_label(*anchor, text, *color, display, window, cx);
        }
    }
}

fn draw_label(
    anchor: ImagePoint,
    text: &str,
    color: Rgba,
    display: &DisplayRect,
    window: &mut Window,
    cx: &mut App,
) {
    let pos = norm_to_canvas(anchor, display);
    let text_color = to_gpui_hsla(color);
    let bg_color = hsla(0.0, 0.0, 0.0, 0.55);

    let font_size = px(LABEL_FONT_SIZE);
    let shaped = window.text_system().shape_line(
        SharedString::from(text),
        font_size,
        &[TextRun {
            len: text.len(),
            font: Font::default(),
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        }],
        None,
    );

    let text_w = shaped.width / px(1.0);
    let text_h = shaped.ascent + shaped.descent;

    let tw = px(text_w);
    let th = text_h;
    let (pad_x, pad_y) = (px(LABEL_PAD_X), px(LABEL_PAD_Y));

    let label_bounds = Bounds::new(
        Point {
            x: pos.x - tw / 2.0 - pad_x,
            y: pos.y - th / 2.0 - pad_y,
        },
        Size {
            width: tw + pad_x * 2.0,
            height: th + pad_y * 2.0,
        },
    );

    window.paint_quad(quad(
        label_bounds,
        Corners::all(px(2.0)),
        bg_color,
        Edges::default(),
        hsla(0.0, 0.0, 0.0, 0.0),
        BorderStyle::Solid,
    ));

    let text_origin = Point {
        x: label_bounds.origin.x + pad_x,
        y: label_bounds.origin.y + pad_y + shaped.ascent,
    };

    let _ = shaped.paint(text_origin, px(0.0), TextAlign::Left, None, window, cx);
}

fn to_gpui_hsla(c: Rgba) -> Hsla {
    r8_to_hsla(c.r, c.g, c.b, c.a)
}

pub(crate) fn build_fill_poly_path(points: &[Point<Pixels>]) -> anyhow::Result<gpui::Path<Pixels>> {
    let mut builder = PathBuilder::fill();
    if let Some(first) = points.first() {
        builder.move_to(*first);
        for pt in &points[1..] {
            builder.line_to(*pt);
        }
        builder.close();
    }
    builder.build()
}

pub(crate) fn build_poly_path(
    points: &[Point<Pixels>],
    closed: bool,
    width_px: f32,
) -> anyhow::Result<gpui::Path<Pixels>> {
    let mut builder = PathBuilder::stroke(px(width_px));
    if let Some(first) = points.first() {
        builder.move_to(*first);
        for pt in &points[1..] {
            builder.line_to(*pt);
        }
        if closed {
            builder.close();
        }
    }
    builder.build()
}
