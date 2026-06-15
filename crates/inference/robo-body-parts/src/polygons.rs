use std::collections::VecDeque;

use crate::grid::map_segmentation_pixel_to_frame;
use crate::types::{BodyPartPolygon, BodyPartPolygonPoint, BodyPartSegmentation};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyPartPolygonConfig {
    pub min_area_px: f32,
    pub simplify_px: f32,
    pub max_points: usize,
}

impl Default for BodyPartPolygonConfig {
    fn default() -> Self {
        Self {
            min_area_px: 128.0,
            simplify_px: 6.0,
            max_points: 24,
        }
    }
}

pub fn build_body_part_polygons(
    segmentation: &BodyPartSegmentation,
    frame_width: u32,
    frame_height: u32,
    config: BodyPartPolygonConfig,
) -> Vec<BodyPartPolygon> {
    if segmentation.width == 0 || segmentation.height == 0 || frame_width == 0 || frame_height == 0
    {
        return Vec::new();
    }

    let seg_w = segmentation.width as usize;
    let seg_h = segmentation.height as usize;
    let mut visited = vec![false; seg_w * seg_h];
    let mut polygons = Vec::new();

    for y in 0..seg_h {
        for x in 0..seg_w {
            let idx = y * seg_w + x;
            if visited[idx] {
                continue;
            }
            visited[idx] = true;
            let class_id = segmentation.class_map.get(idx).copied().unwrap_or(0) as usize;
            if class_id == 0 {
                continue;
            }

            if let Some(poly) = trace_component(
                segmentation,
                frame_width,
                frame_height,
                class_id,
                x,
                y,
                &mut visited,
                config,
            ) {
                polygons.push(poly);
            }
        }
    }

    polygons
}

fn trace_component(
    segmentation: &BodyPartSegmentation,
    frame_width: u32,
    frame_height: u32,
    class_id: usize,
    start_x: usize,
    start_y: usize,
    visited: &mut [bool],
    config: BodyPartPolygonConfig,
) -> Option<BodyPartPolygon> {
    let seg_w = segmentation.width as usize;
    let seg_h = segmentation.height as usize;
    let mut queue = VecDeque::new();
    let mut boundary_points = Vec::new();
    let mut sample_count = 0u32;

    queue.push_back((start_x, start_y));
    while let Some((x, y)) = queue.pop_front() {
        sample_count += 1;

        if is_boundary_pixel(segmentation, x, y, class_id) {
            let (frame_x, frame_y) =
                map_segmentation_pixel_to_frame(segmentation, x, y, frame_width, frame_height);
            boundary_points.push(Point {
                x: frame_x as f32,
                y: frame_y as f32,
            });
        }

        for (nx, ny) in neighbors(x, y, seg_w, seg_h) {
            let nidx = ny * seg_w + nx;
            if visited[nidx] {
                continue;
            }
            if segmentation.class_map.get(nidx).copied().unwrap_or(0) as usize == class_id {
                visited[nidx] = true;
                queue.push_back((nx, ny));
            }
        }
    }

    let area_px = component_area_px(segmentation, frame_width, frame_height, sample_count);
    if sample_count < 3 || area_px < config.min_area_px {
        return None;
    }
    if boundary_points.len() < 3 {
        return None;
    }

    let hull = convex_hull(boundary_points);
    if hull.len() < 3 {
        return None;
    }
    let simplified = simplify_closed_polygon(&hull, config.simplify_px.max(0.0));
    let points = limit_points(simplified, config.max_points.max(3))
        .into_iter()
        .map(|p| BodyPartPolygonPoint { x: p.x, y: p.y })
        .collect::<Vec<_>>();

    if points.len() < 3 {
        return None;
    }

    Some(BodyPartPolygon {
        class_id,
        label: segmentation.class_label(class_id),
        color: segmentation.class_color(class_id),
        points,
        sample_count,
        area_px,
    })
}

fn neighbors(
    x: usize,
    y: usize,
    width: usize,
    height: usize,
) -> impl Iterator<Item = (usize, usize)> {
    let mut out = [(usize::MAX, usize::MAX); 4];
    let mut len = 0usize;
    if x > 0 {
        out[len] = (x - 1, y);
        len += 1;
    }
    if y > 0 {
        out[len] = (x, y - 1);
        len += 1;
    }
    if x + 1 < width {
        out[len] = (x + 1, y);
        len += 1;
    }
    if y + 1 < height {
        out[len] = (x, y + 1);
        len += 1;
    }
    out.into_iter().take(len)
}

fn is_boundary_pixel(
    segmentation: &BodyPartSegmentation,
    x: usize,
    y: usize,
    class_id: usize,
) -> bool {
    let seg_w = segmentation.width as usize;
    let seg_h = segmentation.height as usize;
    if x == 0 || y == 0 || x + 1 == seg_w || y + 1 == seg_h {
        return true;
    }

    [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
        .into_iter()
        .any(|(nx, ny)| segmentation.class_map[ny * seg_w + nx] as usize != class_id)
}

fn component_area_px(
    segmentation: &BodyPartSegmentation,
    frame_width: u32,
    frame_height: u32,
    sample_count: u32,
) -> f32 {
    let source_w = segmentation
        .source_rect
        .map(|rect| rect.width)
        .unwrap_or(frame_width)
        .max(1) as f32;
    let source_h = segmentation
        .source_rect
        .map(|rect| rect.height)
        .unwrap_or(frame_height)
        .max(1) as f32;
    let sample_area = (source_w / segmentation.width.max(1) as f32)
        * (source_h / segmentation.height.max(1) as f32);
    sample_count as f32 * sample_area
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Point {
    x: f32,
    y: f32,
}

fn convex_hull(mut points: Vec<Point>) -> Vec<Point> {
    points.sort_by(|a, b| {
        a.x.partial_cmp(&b.x)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal))
    });
    points.dedup_by(|a, b| (a.x - b.x).abs() < f32::EPSILON && (a.y - b.y).abs() < f32::EPSILON);
    if points.len() <= 3 {
        return points;
    }

    let mut lower = Vec::new();
    for point in &points {
        while lower.len() >= 2
            && cross(lower[lower.len() - 2], lower[lower.len() - 1], *point) <= 0.0
        {
            lower.pop();
        }
        lower.push(*point);
    }

    let mut upper = Vec::new();
    for point in points.iter().rev() {
        while upper.len() >= 2
            && cross(upper[upper.len() - 2], upper[upper.len() - 1], *point) <= 0.0
        {
            upper.pop();
        }
        upper.push(*point);
    }

    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn cross(origin: Point, a: Point, b: Point) -> f32 {
    (a.x - origin.x) * (b.y - origin.y) - (a.y - origin.y) * (b.x - origin.x)
}

fn simplify_closed_polygon(points: &[Point], tolerance_px: f32) -> Vec<Point> {
    if points.len() <= 3 || tolerance_px <= 0.0 {
        return points.to_vec();
    }

    let mut closed = points.to_vec();
    closed.push(points[0]);
    let mut simplified = rdp(&closed, tolerance_px);
    if simplified.last() == simplified.first() {
        simplified.pop();
    }
    if simplified.len() < 3 {
        points.to_vec()
    } else {
        simplified
    }
}

fn rdp(points: &[Point], epsilon: f32) -> Vec<Point> {
    if points.len() < 3 {
        return points.to_vec();
    }

    let mut max_dist = 0.0;
    let mut max_idx = 0usize;
    for idx in 1..points.len() - 1 {
        let dist = perpendicular_distance(points[idx], points[0], points[points.len() - 1]);
        if dist > max_dist {
            max_dist = dist;
            max_idx = idx;
        }
    }

    if max_dist > epsilon {
        let mut left = rdp(&points[..=max_idx], epsilon);
        let right = rdp(&points[max_idx..], epsilon);
        left.pop();
        left.extend(right);
        left
    } else {
        vec![points[0], points[points.len() - 1]]
    }
}

fn perpendicular_distance(point: Point, line_start: Point, line_end: Point) -> f32 {
    let dx = line_end.x - line_start.x;
    let dy = line_end.y - line_start.y;
    if dx.abs() < f32::EPSILON && dy.abs() < f32::EPSILON {
        return ((point.x - line_start.x).powi(2) + (point.y - line_start.y).powi(2)).sqrt();
    }
    let numerator =
        (dy * point.x - dx * point.y + line_end.x * line_start.y - line_end.y * line_start.x).abs();
    let denominator = (dx * dx + dy * dy).sqrt();
    numerator / denominator
}

fn limit_points(points: Vec<Point>, max_points: usize) -> Vec<Point> {
    if points.len() <= max_points {
        return points;
    }

    let step = points.len() as f32 / max_points as f32;
    (0..max_points)
        .map(|idx| points[(idx as f32 * step).floor() as usize])
        .collect()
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
    fn builds_simplified_polygon_for_component() {
        let seg = segmentation(4, 4, vec![0, 0, 0, 0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 0, 0, 0]);

        let polygons = build_body_part_polygons(
            &seg,
            40,
            40,
            BodyPartPolygonConfig {
                min_area_px: 1.0,
                simplify_px: 1.0,
                max_points: 8,
            },
        );

        assert_eq!(polygons.len(), 1);
        assert_eq!(polygons[0].label, "face");
        assert!(polygons[0].points.len() >= 3);
    }

    #[test]
    fn polygon_points_are_remapped_from_crop_to_frame() {
        let mut seg = segmentation(2, 2, vec![1, 1, 1, 1]);
        seg.source_rect = Some(BodyPartCropRect {
            x: 50,
            y: 20,
            width: 20,
            height: 20,
        });

        let polygons = build_body_part_polygons(
            &seg,
            100,
            100,
            BodyPartPolygonConfig {
                min_area_px: 1.0,
                simplify_px: 0.0,
                max_points: 8,
            },
        );

        assert_eq!(polygons.len(), 1);
        assert!(
            polygons[0]
                .points
                .iter()
                .all(|p| p.x >= 50.0 && p.x <= 70.0)
        );
        assert!(
            polygons[0]
                .points
                .iter()
                .all(|p| p.y >= 20.0 && p.y <= 40.0)
        );
    }
}
