use gpui::{Bounds, Hsla, PathBuilder, Pixels, Point, Size, Window, fill as gpuifill, hsla, px};

use robo_contracts::geometry::ImageSize;

use crate::CellCoord;
use crate::FocusZoneRender;
use crate::GridRenderConfig;
use crate::draw::compute_display_rect;

pub(crate) fn draw_grid(
    bounds: Bounds<Pixels>,
    src: ImageSize,
    config: &GridRenderConfig,
    focus_zones: &[FocusZoneRender],
    show_focus_zones: bool,
    focus_zones_opacity: f32,
    grid_opacity: f32,
    hover_cell: Option<(u32, u32)>,
    window: &mut Window,
) {
    draw_square_grid(bounds, src, config, grid_opacity, hover_cell, window);
    if show_focus_zones && focus_zones_opacity > 0.0 {
        draw_focus_zones(bounds, src, focus_zones, focus_zones_opacity, window);
    }
}

fn draw_square_grid(
    bounds: Bounds<Pixels>,
    src: ImageSize,
    config: &GridRenderConfig,
    grid_opacity: f32,
    hover_cell: Option<(u32, u32)>,
    window: &mut Window,
) {
    if src.width == 0 || src.height == 0 {
        return;
    }
    if bounds.size.width <= px(0.0) || bounds.size.height <= px(0.0) {
        return;
    }
    if config.spatial.cell_size == 0 {
        return;
    }

    let display = compute_display_rect(bounds, src);
    let grid_stroke = px(1.0);
    let cs = config.spatial.cell_size as f32;
    let sw = src.width as f32;
    let sh = src.height as f32;

    let base_color = config.color;

    // Hover — soft inner glow + bright bounding outline
    if let Some((hx, hy)) = hover_cell {
        let hx = hx as f32;
        let hy = hy as f32;
        let col = (hx / cs).floor();
        let row = (hy / cs).floor();
        let x0 = col * cs;
        let y0 = row * cs;
        let x1 = (x0 + cs).min(sw);
        let y1 = (y0 + cs).min(sh);

        let norm_x0 = x0 / sw;
        let norm_y0 = y0 / sh;
        let norm_x1 = x1 / sw;
        let norm_y1 = y1 / sh;

        let px0 = display.offset_x + norm_x0 * display.draw_w;
        let py0 = display.offset_y + norm_y0 * display.draw_h;
        let px1 = display.offset_x + norm_x1 * display.draw_w;
        let py1 = display.offset_y + norm_y1 * display.draw_h;

        // Inner glow
        let glow_alpha = (base_color.a * 0.25).min(0.18);
        let glow = hsla(base_color.h, base_color.s, base_color.l, glow_alpha);
        let fill_bounds = Bounds::new(
            Point {
                x: px(px0),
                y: px(py0),
            },
            Size {
                width: px(px1 - px0),
                height: px(py1 - py0),
            },
        );
        window.paint_quad(gpuifill(fill_bounds, glow));

        // Bright outline
        let outline_alpha = (base_color.a * 1.4).min(0.75);
        let outline_color = hsla(base_color.h, base_color.s, base_color.l, outline_alpha);
        let mut path = PathBuilder::stroke(px(1.5));
        path.move_to(Point {
            x: px(px0),
            y: px(py0),
        });
        path.line_to(Point {
            x: px(px1),
            y: px(py0),
        });
        path.line_to(Point {
            x: px(px1),
            y: px(py1),
        });
        path.line_to(Point {
            x: px(px0),
            y: px(py1),
        });
        path.line_to(Point {
            x: px(px0),
            y: px(py0),
        });
        if let Ok(p) = path.build() {
            window.paint_path(p, outline_color);
        }
    }

    let color = gpui::hsla(
        base_color.h,
        base_color.s,
        base_color.l,
        base_color.a * grid_opacity,
    );

    let mut x = cs;
    while x < sw {
        let norm = x / sw;
        let px_x = display.offset_x + norm * display.draw_w;
        let mut path = PathBuilder::stroke(grid_stroke);
        path.move_to(Point {
            x: px(px_x),
            y: px(display.offset_y),
        });
        path.line_to(Point {
            x: px(px_x),
            y: px(display.offset_y + display.draw_h),
        });
        if let Ok(p) = path.build() {
            window.paint_path(p, color);
        }
        x += cs;
    }

    let mut y = cs;
    while y < sh {
        let norm = y / sh;
        let px_y = display.offset_y + norm * display.draw_h;
        let mut path = PathBuilder::stroke(grid_stroke);
        path.move_to(Point {
            x: px(display.offset_x),
            y: px(px_y),
        });
        path.line_to(Point {
            x: px(display.offset_x + display.draw_w),
            y: px(px_y),
        });
        if let Ok(p) = path.build() {
            window.paint_path(p, color);
        }
        y += cs;
    }
}

pub(crate) fn draw_focus_dim(
    bounds: Bounds<Pixels>,
    src: ImageSize,
    config: &GridRenderConfig,
    opacity: f32,
    base_alpha: f32,
    dim_color: Hsla,
    cells_with_detections: &[CellCoord],
    window: &mut Window,
) {
    if src.width == 0 || src.height == 0 {
        return;
    }
    if bounds.size.width <= px(0.0) || bounds.size.height <= px(0.0) {
        return;
    }
    if config.spatial.cell_size == 0 {
        return;
    }

    let cell_set: std::collections::HashSet<CellCoord> =
        cells_with_detections.iter().copied().collect();

    let display = compute_display_rect(bounds, src);
    let cs = config.spatial.cell_size as f32;
    let sw = src.width as f32;
    let sh = src.height as f32;

    let num_cols = (sw / cs).ceil() as u32;
    let num_rows = (sh / cs).ceil() as u32;

    let dim_alpha = (base_alpha * opacity).min(1.0);
    let full_dim = hsla(dim_color.h, dim_color.s, dim_color.l, dim_alpha);
    let half_dim = hsla(dim_color.h, dim_color.s, dim_color.l, dim_alpha * 0.5);

    paint_detection_glow(
        cells_with_detections,
        num_cols,
        num_rows,
        cs,
        sw,
        sh,
        &display,
        base_alpha,
        opacity,
        window,
    );

    let feather_ring = build_feather_ring(cells_with_detections, num_cols, num_rows, &cell_set);

    for &(col, row) in &feather_ring {
        let b = cell_bounds(col, row, cs, sw, sh, &display);
        window.paint_quad(gpuifill(b, half_dim));
    }

    paint_dim_veil_rle(
        num_cols,
        num_rows,
        cs,
        sw,
        sh,
        &display,
        &cell_set,
        &feather_ring,
        full_dim,
        window,
    );
}

// ── Layer 1: backlight glow on detection cells ──
// Barely perceptible warm brightening — makes detection zones feel
// "lit from within" while everything else recedes.

fn paint_detection_glow(
    detection_cells: &[CellCoord],
    num_cols: u32,
    num_rows: u32,
    cs: f32,
    sw: f32,
    sh: f32,
    display: &crate::draw::DisplayRect,
    base_alpha: f32,
    opacity: f32,
    window: &mut Window,
) {
    let glow_alpha = (base_alpha * opacity * 0.06).min(0.045);
    if glow_alpha <= 0.001 {
        return;
    }
    let glow = hsla(0.14, 0.5, 0.96, glow_alpha);
    for &(col, row) in detection_cells {
        if col >= num_cols || row >= num_rows {
            continue;
        }
        let b = cell_bounds(col, row, cs, sw, sh, display);
        window.paint_quad(gpuifill(b, glow));
    }
}

// ── Layer 2: edge feathering — 1-cell ring at half opacity ──
// Softens the hard pixel boundary between dimmed cells and detection zones.
// Feels organic, like a physical scrim with a feathered edge.

fn build_feather_ring(
    detection_cells: &[CellCoord],
    num_cols: u32,
    num_rows: u32,
    cell_set: &std::collections::HashSet<CellCoord>,
) -> std::collections::HashSet<CellCoord> {
    let mut ring = std::collections::HashSet::new();
    for &(col, row) in detection_cells {
        if col >= num_cols || row >= num_rows {
            continue;
        }
        for dc in -1i32..=1i32 {
            for dr in -1i32..=1i32 {
                if dc == 0 && dr == 0 {
                    continue;
                }
                let nc = col as i32 + dc;
                let nr = row as i32 + dr;
                if nc >= 0 && nc < num_cols as i32 && nr >= 0 && nr < num_rows as i32 {
                    let key = (nc as u32, nr as u32);
                    if !cell_set.contains(&key) {
                        ring.insert(key);
                    }
                }
            }
        }
    }
    ring
}

// ── Layer 3: RLE-merged full dim on remaining cells ──
// Cells without detections and outside the feathered border ring
// get the full dim treatment, merged into wide quads per row.

fn paint_dim_veil_rle(
    num_cols: u32,
    num_rows: u32,
    cs: f32,
    sw: f32,
    sh: f32,
    display: &crate::draw::DisplayRect,
    cell_set: &std::collections::HashSet<CellCoord>,
    feather_ring: &std::collections::HashSet<CellCoord>,
    dim_color: Hsla,
    window: &mut Window,
) {
    for row in 0..num_rows {
        let y0 = row as f32 * cs;
        let y1 = (y0 + cs).min(sh);
        let norm_y0 = y0 / sh;
        let norm_y1 = y1 / sh;
        let py0 = display.offset_y + norm_y0 * display.draw_h;
        let py1 = display.offset_y + norm_y1 * display.draw_h;
        let qh = px((py1 - py0).max(1.0));

        let mut col: u32 = 0;
        while col < num_cols {
            let key = (col, row);
            if cell_set.contains(&key) || feather_ring.contains(&key) {
                col += 1;
                continue;
            }
            let run_start = col;
            while col < num_cols {
                let k = (col, row);
                if cell_set.contains(&k) || feather_ring.contains(&k) {
                    break;
                }
                col += 1;
            }
            let run_end = col;

            let x0 = run_start as f32 * cs;
            let x1 = (run_end as f32 * cs).min(sw);
            let norm_x0 = x0 / sw;
            let norm_x1 = x1 / sw;
            let px0 = display.offset_x + norm_x0 * display.draw_w;
            let px1 = display.offset_x + norm_x1 * display.draw_w;

            let fill_bounds = Bounds::new(
                Point {
                    x: px(px0),
                    y: px(py0),
                },
                Size {
                    width: px((px1 - px0).max(1.0)),
                    height: qh,
                },
            );
            window.paint_quad(gpuifill(fill_bounds, dim_color));
        }
    }
}

// ── Shared: cell column/row → canvas Bounds ──
// Single source of truth for the coordinate transformation repeated
// across all three focus-dim layers.

pub(crate) fn cell_bounds(
    col: u32,
    row: u32,
    cs: f32,
    sw: f32,
    sh: f32,
    display: &crate::draw::DisplayRect,
) -> Bounds<Pixels> {
    let x0 = col as f32 * cs;
    let y0 = row as f32 * cs;
    let x1 = (x0 + cs).min(sw);
    let y1 = (y0 + cs).min(sh);
    let norm_x0 = x0 / sw;
    let norm_y0 = y0 / sh;
    let norm_x1 = x1 / sw;
    let norm_y1 = y1 / sh;
    let px0 = display.offset_x + norm_x0 * display.draw_w;
    let py0 = display.offset_y + norm_y0 * display.draw_h;
    let px1 = display.offset_x + norm_x1 * display.draw_w;
    let py1 = display.offset_y + norm_y1 * display.draw_h;
    Bounds::new(
        Point {
            x: px(px0),
            y: px(py0),
        },
        Size {
            width: px((px1 - px0).max(1.0)),
            height: px((py1 - py0).max(1.0)),
        },
    )
}

fn draw_focus_zones(
    bounds: Bounds<Pixels>,
    src: ImageSize,
    focus_zones: &[FocusZoneRender],
    opacity: f32,
    window: &mut Window,
) {
    if src.width == 0 || src.height == 0 {
        return;
    }
    if bounds.size.width <= px(0.0) || bounds.size.height <= px(0.0) {
        return;
    }

    let display = compute_display_rect(bounds, src);
    let sw = src.width as f32;
    let sh = src.height as f32;

    for zone_render in focus_zones {
        let color = zone_render.color;
        let fill_color = hsla(color.h, color.s, color.l, color.a * opacity);
        let border_color = hsla(
            color.h,
            color.s,
            color.l,
            ((color.a * 1.6).min(0.75)) * opacity,
        );
        let accent_color = hsla(
            color.h,
            color.s,
            color.l,
            ((color.a * 2.0).min(0.9)) * opacity,
        );

        let zone = &zone_render.zone;
        let mut first_cell_corner: Option<(f32, f32)> = None;

        for cell in &zone.cells {
            let bbox = cell.to_bbox(src.width, src.height);
            let norm_x0 = (bbox.min.x / sw).clamp(0.0, 1.0);
            let norm_y0 = (bbox.min.y / sh).clamp(0.0, 1.0);
            let norm_x1 = (bbox.max.x / sw).clamp(0.0, 1.0);
            let norm_y1 = (bbox.max.y / sh).clamp(0.0, 1.0);

            let px0 = display.offset_x + norm_x0 * display.draw_w;
            let py0 = display.offset_y + norm_y0 * display.draw_h;
            let px1 = display.offset_x + norm_x1 * display.draw_w;
            let py1 = display.offset_y + norm_y1 * display.draw_h;

            if first_cell_corner.is_none() {
                first_cell_corner = Some((px0, py0));
            }

            let fill_bounds = Bounds::new(
                Point {
                    x: px(px0),
                    y: px(py0),
                },
                Size {
                    width: px((px1 - px0).max(1.0)),
                    height: px((py1 - py0).max(1.0)),
                },
            );

            window.paint_quad(gpuifill(fill_bounds, fill_color));

            let mut path = PathBuilder::stroke(px(1.0));
            path.move_to(Point {
                x: px(px0),
                y: px(py0),
            });
            path.line_to(Point {
                x: px(px1),
                y: px(py0),
            });
            path.line_to(Point {
                x: px(px1),
                y: px(py1),
            });
            path.line_to(Point {
                x: px(px0),
                y: px(py1),
            });
            path.line_to(Point {
                x: px(px0),
                y: px(py0),
            });
            if let Ok(p) = path.build() {
                window.paint_path(p, border_color);
            }
        }

        // Zone accent marker at the first cell
        if let Some((ax, ay)) = first_cell_corner {
            let marker_size = 8.0;
            let accent_bounds = Bounds::new(
                Point {
                    x: px(ax - marker_size * 0.3),
                    y: px(ay - marker_size * 0.3),
                },
                Size {
                    width: px(marker_size),
                    height: px(marker_size),
                },
            );
            window.paint_quad(gpuifill(accent_bounds, accent_color));
        }
    }
}
