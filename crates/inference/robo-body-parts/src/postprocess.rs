use crate::types::{BodyPartColor, BodyPartSegmentation};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LogitLayout {
    Nchw,
    Nhwc,
    Chw,
    Hwc,
}

pub fn postprocess_body_part_logits(
    logits: &[f32],
    shape: &[i64],
    classes: &[String],
    colors: &[BodyPartColor],
) -> anyhow::Result<BodyPartSegmentation> {
    let (layout, class_count, height, width) = infer_logits_layout(shape, classes.len())?;
    let expected = class_count
        .checked_mul(height)
        .and_then(|v| v.checked_mul(width))
        .ok_or_else(|| anyhow::anyhow!("body-parts logits shape overflow: {shape:?}"))?;
    if logits.len() < expected {
        anyhow::bail!(
            "body-parts logits length {} is smaller than expected {} for shape {:?}",
            logits.len(),
            expected,
            shape
        );
    }

    let mut class_map = vec![0u16; width * height];
    let mut confidence_map = vec![0.0f32; width * height];

    for y in 0..height {
        for x in 0..width {
            let mut best_class = 0usize;
            let mut best_score = f32::NEG_INFINITY;
            for class_id in 0..class_count {
                let score =
                    logits[logit_offset(layout, class_id, y, x, class_count, height, width)];
                if score > best_score {
                    best_score = score;
                    best_class = class_id;
                }
            }
            let idx = y * width + x;
            class_map[idx] = best_class as u16;
            confidence_map[idx] =
                softmax_confidence(logits, layout, best_class, y, x, class_count, height, width);
        }
    }

    Ok(BodyPartSegmentation {
        width: width as u32,
        height: height as u32,
        class_map,
        confidence_map,
        classes: classes.to_vec(),
        colors: colors.to_vec(),
        source_rect: None,
        person_rect: None,
    })
}

fn softmax_confidence(
    logits: &[f32],
    layout: LogitLayout,
    best_class: usize,
    y: usize,
    x: usize,
    class_count: usize,
    height: usize,
    width: usize,
) -> f32 {
    let mut max_score = f32::NEG_INFINITY;
    for class_id in 0..class_count {
        let score = logits[logit_offset(layout, class_id, y, x, class_count, height, width)];
        max_score = max_score.max(score);
    }

    let mut denom = 0.0f32;
    for class_id in 0..class_count {
        let score = logits[logit_offset(layout, class_id, y, x, class_count, height, width)];
        denom += (score - max_score).exp();
    }
    if denom <= f32::EPSILON {
        return 0.0;
    }

    let best_score = logits[logit_offset(layout, best_class, y, x, class_count, height, width)];
    ((best_score - max_score).exp() / denom).clamp(0.0, 1.0)
}

fn infer_logits_layout(
    shape: &[i64],
    configured_classes: usize,
) -> anyhow::Result<(LogitLayout, usize, usize, usize)> {
    let dims: Vec<usize> = shape
        .iter()
        .map(|dim| {
            if *dim <= 0 {
                anyhow::bail!("body-parts logits shape contains dynamic/invalid dim: {shape:?}");
            }
            Ok(*dim as usize)
        })
        .collect::<anyhow::Result<_>>()?;

    match dims.as_slice() {
        [1, c, h, w] if looks_like_class_dim(*c, configured_classes) => {
            Ok((LogitLayout::Nchw, *c, *h, *w))
        }
        [1, h, w, c] if looks_like_class_dim(*c, configured_classes) => {
            Ok((LogitLayout::Nhwc, *c, *h, *w))
        }
        [c, h, w] if looks_like_class_dim(*c, configured_classes) => {
            Ok((LogitLayout::Chw, *c, *h, *w))
        }
        [h, w, c] if looks_like_class_dim(*c, configured_classes) => {
            Ok((LogitLayout::Hwc, *c, *h, *w))
        }
        _ => anyhow::bail!("unsupported body-parts logits shape: {shape:?}"),
    }
}

fn looks_like_class_dim(dim: usize, configured_classes: usize) -> bool {
    if configured_classes > 0 {
        dim == configured_classes
    } else {
        (2..=512).contains(&dim)
    }
}

fn logit_offset(
    layout: LogitLayout,
    class_id: usize,
    y: usize,
    x: usize,
    class_count: usize,
    height: usize,
    width: usize,
) -> usize {
    match layout {
        LogitLayout::Nchw => class_id * height * width + y * width + x,
        LogitLayout::Nhwc => (y * width + x) * class_count + class_id,
        LogitLayout::Chw => class_id * height * width + y * width + x,
        LogitLayout::Hwc => (y * width + x) * class_count + class_id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classes() -> Vec<String> {
        vec!["background".into(), "face".into(), "hand".into()]
    }

    fn colors() -> Vec<BodyPartColor> {
        vec![[0, 0, 0, 255], [255, 0, 0, 255], [0, 255, 0, 255]]
    }

    #[test]
    fn argmax_postprocesses_nchw_logits() {
        let logits = vec![0.9, 0.1, 0.1, 0.1, 0.1, 0.8, 0.1, 0.2, 0.0, 0.2, 0.7, 0.3];

        let seg =
            postprocess_body_part_logits(&logits, &[1, 3, 2, 2], &classes(), &colors()).unwrap();

        assert_eq!(seg.width, 2);
        assert_eq!(seg.height, 2);
        assert_eq!(seg.class_map, vec![0, 1, 2, 2]);
    }

    #[test]
    fn argmax_postprocesses_nhwc_logits() {
        let logits = vec![0.9, 0.1, 0.0, 0.1, 0.8, 0.2, 0.1, 0.1, 0.7, 0.1, 0.2, 0.3];

        let seg =
            postprocess_body_part_logits(&logits, &[1, 2, 2, 3], &classes(), &colors()).unwrap();

        assert_eq!(seg.class_map, vec![0, 1, 2, 2]);
    }
}
