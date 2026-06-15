use ndarray::Array4;

const IMAGENET_MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const IMAGENET_STD: [f32; 3] = [0.229, 0.224, 0.225];

pub(crate) fn preprocess_bgra(
    pixels: &[u8],
    orig_w: u32,
    orig_h: u32,
    model_w: u32,
    model_h: u32,
) -> anyhow::Result<ort::value::Tensor<f32>> {
    let ow = orig_w as usize;
    let oh = orig_h as usize;
    let mw = model_w as usize;
    let mh = model_h as usize;

    if pixels.len() < ow.saturating_mul(oh).saturating_mul(4) {
        anyhow::bail!(
            "body-parts input has {} bytes, expected at least {}",
            pixels.len(),
            ow.saturating_mul(oh).saturating_mul(4)
        );
    }

    let stride_hw = mh * mw;
    let mut chw_data = vec![0.0f32; 3 * stride_hw];
    let scale_x = ow as f32 / mw as f32;
    let scale_y = oh as f32 / mh as f32;

    for out_y in 0..mh {
        for out_x in 0..mw {
            let src_x = (out_x as f32 * scale_x) as usize;
            let src_y = (out_y as f32 * scale_y) as usize;
            let src_idx = (src_y.min(oh - 1) * ow + src_x.min(ow - 1)) * 4;

            let b = pixels[src_idx] as f32 / 255.0;
            let g = pixels[src_idx + 1] as f32 / 255.0;
            let r = pixels[src_idx + 2] as f32 / 255.0;
            let rgb = [r, g, b];

            let dst_idx = out_y * mw + out_x;
            for channel in 0..3 {
                chw_data[channel * stride_hw + dst_idx] =
                    (rgb[channel] - IMAGENET_MEAN[channel]) / IMAGENET_STD[channel];
            }
        }
    }

    let arr = Array4::from_shape_vec((1, 3, mh, mw), chw_data)
        .map_err(|err| anyhow::anyhow!("body-parts tensor shape error: {err}"))?;
    Ok(ort::value::Tensor::from_array(arr)?)
}
