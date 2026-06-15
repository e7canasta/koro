use crate::types::BodyPartCropRect;

pub fn body_part_crop_from_bbox(
    frame_width: u32,
    frame_height: u32,
    bbox_min_x: f32,
    bbox_min_y: f32,
    bbox_max_x: f32,
    bbox_max_y: f32,
    model_width: u32,
    model_height: u32,
    padding_pct: f32,
    crop_aspect_ratio: Option<f32>,
    target_person_height: f32,
) -> Option<BodyPartCropRect> {
    if frame_width == 0 || frame_height == 0 || model_width == 0 || model_height == 0 {
        return None;
    }
    if !bbox_min_x.is_finite()
        || !bbox_min_y.is_finite()
        || !bbox_max_x.is_finite()
        || !bbox_max_y.is_finite()
    {
        return None;
    }

    let min_x = bbox_min_x.min(bbox_max_x).clamp(0.0, 1.0) * frame_width as f32;
    let min_y = bbox_min_y.min(bbox_max_y).clamp(0.0, 1.0) * frame_height as f32;
    let max_x = bbox_min_x.max(bbox_max_x).clamp(0.0, 1.0) * frame_width as f32;
    let max_y = bbox_min_y.max(bbox_max_y).clamp(0.0, 1.0) * frame_height as f32;
    let bbox_w = max_x - min_x;
    let bbox_h = max_y - min_y;
    if bbox_w <= 1.0 || bbox_h <= 1.0 {
        return None;
    }

    let padding = padding_pct.clamp(0.0, 1.0);
    let target_aspect = crop_aspect_ratio
        .filter(|ratio| ratio.is_finite() && *ratio > 0.0)
        .unwrap_or(model_width as f32 / model_height as f32);
    let target_person_height = target_person_height.clamp(0.25, 0.95);
    let padded_w = bbox_w * (1.0 + padding * 2.0);
    let padded_h = bbox_h * (1.0 + padding * 2.0);

    let mut crop_h = (bbox_h / target_person_height).max(padded_h);
    let mut crop_w = crop_h * target_aspect;
    if crop_w < padded_w {
        crop_w = padded_w;
        crop_h = crop_w / target_aspect;
    }
    crop_w = crop_w.min(frame_width as f32).max(1.0);
    crop_h = crop_h.min(frame_height as f32).max(1.0);

    let cx = (min_x + max_x) * 0.5;
    let cy = (min_y + max_y) * 0.5;
    let x0 = cx - crop_w * 0.5;
    let y0 = cy - crop_h * 0.5;
    let x1 = cx + crop_w * 0.5;
    let y1 = cy + crop_h * 0.5;

    float_rect_to_frame_crop(x0, y0, x1, y1, frame_width, frame_height)
}

pub fn crop_bgra(
    pixels: &[u8],
    frame_width: u32,
    frame_height: u32,
    crop: BodyPartCropRect,
) -> anyhow::Result<Vec<u8>> {
    if crop.width == 0 || crop.height == 0 {
        anyhow::bail!("body-parts crop is empty");
    }
    if crop.x.saturating_add(crop.width) > frame_width
        || crop.y.saturating_add(crop.height) > frame_height
    {
        anyhow::bail!("body-parts crop is outside frame bounds");
    }

    let frame_stride = frame_width as usize * 4;
    let expected = frame_stride.saturating_mul(frame_height as usize);
    if pixels.len() < expected {
        anyhow::bail!(
            "body-parts crop input has {} bytes, expected at least {}",
            pixels.len(),
            expected
        );
    }

    let crop_stride = crop.width as usize * 4;
    let mut out = vec![0u8; crop_stride * crop.height as usize];
    for row in 0..crop.height as usize {
        let src_start = ((crop.y as usize + row) * frame_width as usize + crop.x as usize) * 4;
        let dst_start = row * crop_stride;
        out[dst_start..dst_start + crop_stride]
            .copy_from_slice(&pixels[src_start..src_start + crop_stride]);
    }
    Ok(out)
}

fn float_rect_to_frame_crop(
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    frame_width: u32,
    frame_height: u32,
) -> Option<BodyPartCropRect> {
    let (fx0, fx1) = fit_axis((x0 + x1) * 0.5, x1 - x0, frame_width as f32);
    let (fy0, fy1) = fit_axis((y0 + y1) * 0.5, y1 - y0, frame_height as f32);

    let ix0 = fx0.floor().clamp(0.0, frame_width as f32 - 1.0) as u32;
    let iy0 = fy0.floor().clamp(0.0, frame_height as f32 - 1.0) as u32;
    let ix1 = fx1.ceil().clamp(ix0 as f32 + 1.0, frame_width as f32) as u32;
    let iy1 = fy1.ceil().clamp(iy0 as f32 + 1.0, frame_height as f32) as u32;

    Some(BodyPartCropRect {
        x: ix0,
        y: iy0,
        width: ix1 - ix0,
        height: iy1 - iy0,
    })
}

fn fit_axis(center: f32, size: f32, limit: f32) -> (f32, f32) {
    let size = size.clamp(1.0, limit.max(1.0));
    let mut start = center - size * 0.5;
    let mut end = start + size;
    if start < 0.0 {
        end -= start;
        start = 0.0;
    }
    if end > limit {
        start -= end - limit;
        end = limit;
    }
    (start.max(0.0), end.min(limit))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_expands_and_stays_inside_frame() {
        let crop = body_part_crop_from_bbox(
            640,
            360,
            0.4,
            0.2,
            0.6,
            0.8,
            640,
            360,
            0.15,
            Some(1.0),
            0.75,
        )
        .unwrap();

        assert!(crop.width >= 288);
        assert!(crop.height >= 288);
        assert!(crop.x + crop.width <= 640);
        assert!(crop.y + crop.height <= 360);
    }

    #[test]
    fn crop_bgra_copies_rows() {
        let pixels: Vec<u8> = (0..4 * 4 * 4).map(|v| v as u8).collect();
        let crop = BodyPartCropRect {
            x: 1,
            y: 1,
            width: 2,
            height: 2,
        };

        let out = crop_bgra(&pixels, 4, 4, crop).unwrap();

        assert_eq!(out.len(), 16);
        assert_eq!(&out[0..8], &pixels[20..28]);
        assert_eq!(&out[8..16], &pixels[36..44]);
    }
}
