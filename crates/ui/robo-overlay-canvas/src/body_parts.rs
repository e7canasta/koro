use gpui::{Bounds, Hsla, Pixels, Window, fill as gpuifill, hsla, px};
use robo_contracts::geometry::ImageSize;

use crate::draw::{DisplayRect, compute_display_rect};

#[derive(Clone, Debug)]
pub struct BodyPartCellRender {
    pub col: u32,
    pub row: u32,
    pub cell_size_px: u32,
    pub color: Hsla,
}

pub(crate) fn draw_body_part_cells(
    bounds: Bounds<Pixels>,
    src: ImageSize,
    cells: &[BodyPartCellRender],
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
    let sw = src.width as f32;
    let sh = src.height as f32;
    for cell in cells {
        let cell_bounds = body_part_cell_canvas_bounds(cell, sw, sh, &display);
        let color = hsla(
            cell.color.h,
            cell.color.s,
            cell.color.l,
            (cell.color.a * opacity).clamp(0.0, 1.0),
        );
        window.paint_quad(gpuifill(cell_bounds, color));
    }
}

pub(crate) fn body_part_cell_canvas_bounds(
    cell: &BodyPartCellRender,
    source_width: f32,
    source_height: f32,
    display: &DisplayRect,
) -> Bounds<Pixels> {
    let bounds = crate::grid::cell_bounds(
        cell.col,
        cell.row,
        cell.cell_size_px.max(1) as f32,
        source_width,
        source_height,
        display,
    );
    let bleed = px(0.75);
    Bounds::new(
        gpui::Point {
            x: bounds.origin.x - bleed,
            y: bounds.origin.y - bleed,
        },
        gpui::Size {
            width: bounds.size.width + bleed * 2.0,
            height: bounds.size.height + bleed * 2.0,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{hsla, px};

    #[test]
    fn converts_body_part_square_cell_to_canvas_bounds() {
        let display = DisplayRect {
            draw_w: 200.0,
            draw_h: 100.0,
            offset_x: 10.0,
            offset_y: 20.0,
        };
        let cell = BodyPartCellRender {
            col: 1,
            row: 2,
            cell_size_px: 10,
            color: hsla(0.0, 1.0, 0.5, 1.0),
        };
        let bounds = body_part_cell_canvas_bounds(&cell, 100.0, 100.0, &display);

        assert_eq!(bounds.origin.x, px(29.25));
        assert_eq!(bounds.origin.y, px(39.25));
        assert_eq!(bounds.size.width, px(21.5));
        assert_eq!(bounds.size.height, px(11.5));
    }
}
