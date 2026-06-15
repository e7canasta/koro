use std::collections::HashMap;

use crate::types::{BodyPartGridCell, BodyPartSegmentation};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyPartGridConfig {
    pub cell_size_px: u32,
    pub min_coverage: f32,
    pub min_confidence: f32,
    pub clip_to_person_bbox: bool,
    pub fill_internal_gaps: bool,
}

impl Default for BodyPartGridConfig {
    fn default() -> Self {
        Self {
            cell_size_px: 32,
            min_coverage: 0.25,
            min_confidence: 0.55,
            clip_to_person_bbox: true,
            fill_internal_gaps: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BodyPartGridSummary {
    pub cells: Vec<BodyPartGridCell>,
    pub cell_size_px: u32,
}

#[derive(Default)]
struct CellAccum {
    total: u32,
    counts: HashMap<usize, u32>,
}

pub fn aggregate_body_part_grid(
    segmentation: &BodyPartSegmentation,
    frame_width: u32,
    frame_height: u32,
    config: BodyPartGridConfig,
) -> BodyPartGridSummary {
    let cell_size_px = config.cell_size_px.max(1);
    if segmentation.width == 0 || segmentation.height == 0 || frame_width == 0 || frame_height == 0
    {
        return BodyPartGridSummary {
            cells: Vec::new(),
            cell_size_px,
        };
    }

    let mut cells: HashMap<(u32, u32), CellAccum> = HashMap::new();
    let seg_w = segmentation.width as usize;
    let seg_h = segmentation.height as usize;
    let min_confidence = config.min_confidence.clamp(0.0, 1.0);

    for y in 0..seg_h {
        for x in 0..seg_w {
            let idx = y * seg_w + x;
            let class_id = segmentation.class_map.get(idx).copied().unwrap_or(0) as usize;
            if class_id == 0 {
                continue;
            }
            let confidence = segmentation.confidence_map.get(idx).copied().unwrap_or(1.0);
            if confidence < min_confidence {
                continue;
            }
            let (sx, sy) =
                map_segmentation_pixel_to_frame(segmentation, x, y, frame_width, frame_height);
            if config.clip_to_person_bbox && !point_in_person_rect(segmentation, sx, sy) {
                continue;
            }
            let key = (sx / cell_size_px, sy / cell_size_px);
            let entry = cells.entry(key).or_default();
            entry.total += 1;
            *entry.counts.entry(class_id).or_insert(0) += 1;
        }
    }

    let mut output: Vec<BodyPartGridCell> = cells
        .into_iter()
        .filter_map(|((col, row), accum)| {
            let (class_id, dominant_count) =
                accum.counts.into_iter().max_by_key(|(_, count)| *count)?;
            let coverage = dominant_count as f32 / accum.total.max(1) as f32;
            if coverage < config.min_coverage {
                return None;
            }
            Some(BodyPartGridCell {
                col,
                row,
                cell_size_px,
                class_id,
                label: segmentation.class_label(class_id),
                color: segmentation.class_color(class_id),
                coverage,
                sample_count: accum.total,
                dominant_count,
            })
        })
        .collect();

    if config.fill_internal_gaps {
        fill_internal_grid_gaps(&mut output, segmentation, cell_size_px);
    }

    output.sort_by_key(|cell| (cell.row, cell.col));

    BodyPartGridSummary {
        cells: output,
        cell_size_px,
    }
}

fn point_in_person_rect(segmentation: &BodyPartSegmentation, x: u32, y: u32) -> bool {
    let Some(rect) = segmentation.person_rect else {
        return true;
    };
    let x1 = rect.x.saturating_add(rect.width);
    let y1 = rect.y.saturating_add(rect.height);
    x >= rect.x && x < x1 && y >= rect.y && y < y1
}

fn fill_internal_grid_gaps(
    cells: &mut Vec<BodyPartGridCell>,
    segmentation: &BodyPartSegmentation,
    cell_size_px: u32,
) {
    if cells.len() < 2 {
        return;
    }

    let min_col = cells.iter().map(|cell| cell.col).min().unwrap_or(0);
    let max_col = cells.iter().map(|cell| cell.col).max().unwrap_or(0);
    let min_row = cells.iter().map(|cell| cell.row).min().unwrap_or(0);
    let max_row = cells.iter().map(|cell| cell.row).max().unwrap_or(0);
    let existing: HashMap<(u32, u32), usize> = cells
        .iter()
        .enumerate()
        .map(|(idx, cell)| ((cell.col, cell.row), idx))
        .collect();
    let mut additions = Vec::new();

    for row in min_row..=max_row {
        for col in min_col..=max_col {
            if existing.contains_key(&(col, row)) {
                continue;
            }

            let left = col
                .checked_sub(1)
                .and_then(|c| existing.get(&(c, row)).copied());
            let right = existing.get(&(col + 1, row)).copied();
            let up = row
                .checked_sub(1)
                .and_then(|r| existing.get(&(col, r)).copied());
            let down = existing.get(&(col, row + 1)).copied();

            let enclosed = left.is_some() && right.is_some() || up.is_some() && down.is_some();
            if !enclosed {
                continue;
            }

            let mut neighbor_counts: HashMap<usize, u32> = HashMap::new();
            for idx in [left, right, up, down].into_iter().flatten() {
                *neighbor_counts.entry(cells[idx].class_id).or_default() += 1;
            }
            let Some((class_id, _)) = neighbor_counts.into_iter().max_by_key(|(_, count)| *count)
            else {
                continue;
            };

            additions.push(BodyPartGridCell {
                col,
                row,
                cell_size_px,
                class_id,
                label: segmentation.class_label(class_id),
                color: segmentation.class_color(class_id),
                coverage: 1.0,
                sample_count: 0,
                dominant_count: 0,
            });
        }
    }

    cells.extend(additions);
}

pub(crate) fn map_segmentation_pixel_to_frame(
    segmentation: &BodyPartSegmentation,
    x: usize,
    y: usize,
    frame_width: u32,
    frame_height: u32,
) -> (u32, u32) {
    let (base_x, base_y, base_w, base_h) = segmentation
        .source_rect
        .map(|rect| (rect.x, rect.y, rect.width, rect.height))
        .unwrap_or((0, 0, frame_width, frame_height));

    let sx = base_x as f32
        + ((x as f32 + 0.5) / segmentation.width.max(1) as f32) * base_w.max(1) as f32;
    let sy = base_y as f32
        + ((y as f32 + 0.5) / segmentation.height.max(1) as f32) * base_h.max(1) as f32;

    (
        sx.floor().clamp(0.0, frame_width.saturating_sub(1) as f32) as u32,
        sy.floor().clamp(0.0, frame_height.saturating_sub(1) as f32) as u32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BodyPartCropRect;

    fn segmentation(width: u32, height: u32, class_map: Vec<u16>) -> BodyPartSegmentation {
        BodyPartSegmentation {
            width,
            height,
            class_map,
            confidence_map: vec![1.0; width as usize * height as usize],
            classes: vec!["background".into(), "face".into(), "hand".into()],
            colors: vec![[0, 0, 0, 255], [255, 0, 0, 255], [0, 255, 0, 255]],
            source_rect: None,
            person_rect: None,
        }
    }

    #[test]
    fn aggregates_body_parts_to_square_grid_cells() {
        let seg = segmentation(2, 2, vec![1, 0, 0, 2]);
        let summary = aggregate_body_part_grid(
            &seg,
            64,
            64,
            BodyPartGridConfig {
                cell_size_px: 32,
                min_coverage: 0.25,
                min_confidence: 0.0,
                clip_to_person_bbox: false,
                fill_internal_gaps: true,
            },
        );

        assert_eq!(summary.cell_size_px, 32);
        assert_eq!(summary.cells.len(), 2);
        assert_eq!((summary.cells[0].col, summary.cells[0].row), (0, 0));
        assert_eq!(summary.cells[0].label, "face");
        assert_eq!((summary.cells[1].col, summary.cells[1].row), (1, 1));
        assert_eq!(summary.cells[1].label, "hand");
    }

    #[test]
    fn remaps_crop_mask_to_original_frame_cells() {
        let mut seg = segmentation(2, 2, vec![1, 1, 2, 2]);
        seg.source_rect = Some(BodyPartCropRect {
            x: 32,
            y: 16,
            width: 32,
            height: 32,
        });

        let summary = aggregate_body_part_grid(
            &seg,
            128,
            128,
            BodyPartGridConfig {
                cell_size_px: 32,
                min_coverage: 0.25,
                min_confidence: 0.0,
                clip_to_person_bbox: false,
                fill_internal_gaps: true,
            },
        );

        assert_eq!(summary.cells.len(), 2);
        assert_eq!((summary.cells[0].col, summary.cells[0].row), (1, 0));
        assert_eq!((summary.cells[1].col, summary.cells[1].row), (1, 1));
    }

    #[test]
    fn respects_min_coverage_between_body_part_classes() {
        let seg = segmentation(2, 1, vec![1, 2]);
        let summary = aggregate_body_part_grid(
            &seg,
            128,
            128,
            BodyPartGridConfig {
                cell_size_px: 128,
                min_coverage: 0.75,
                min_confidence: 0.0,
                clip_to_person_bbox: false,
                fill_internal_gaps: true,
            },
        );

        assert!(summary.cells.is_empty());
    }

    #[test]
    fn fills_single_cell_gap_between_body_part_regions() {
        let seg = segmentation(3, 1, vec![1, 0, 2]);
        let summary = aggregate_body_part_grid(
            &seg,
            96,
            32,
            BodyPartGridConfig {
                cell_size_px: 32,
                min_coverage: 0.25,
                min_confidence: 0.0,
                clip_to_person_bbox: false,
                fill_internal_gaps: true,
            },
        );

        assert_eq!(summary.cells.len(), 3);
        assert!(
            summary
                .cells
                .iter()
                .any(|cell| (cell.col, cell.row) == (1, 0))
        );
    }

    #[test]
    fn clips_grid_to_person_bbox_and_confidence() {
        let mut seg = segmentation(4, 1, vec![1, 1, 1, 1]);
        seg.confidence_map = vec![1.0, 0.1, 1.0, 1.0];
        seg.person_rect = Some(BodyPartCropRect {
            x: 0,
            y: 0,
            width: 64,
            height: 32,
        });

        let summary = aggregate_body_part_grid(
            &seg,
            128,
            32,
            BodyPartGridConfig {
                cell_size_px: 32,
                min_coverage: 0.25,
                min_confidence: 0.55,
                clip_to_person_bbox: true,
                fill_internal_gaps: false,
            },
        );

        assert_eq!(summary.cells.len(), 1);
        assert_eq!((summary.cells[0].col, summary.cells[0].row), (0, 0));
    }
}
