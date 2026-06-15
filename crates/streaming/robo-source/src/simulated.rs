use std::sync::Arc;

use image::RgbaImage;
use tokio::sync::mpsc;

use crate::SourcePixelFormat;

pub struct SimulatedSource;

impl SimulatedSource {
    pub fn spawn(
        width: u32,
        height: u32,
        fps: f32,
    ) -> anyhow::Result<(
        mpsc::UnboundedReceiver<Arc<RgbaImage>>,
        tokio::task::JoinHandle<()>,
    )> {
        Self::spawn_with_format(width, height, fps, SourcePixelFormat::Rgba)
    }

    pub fn spawn_with_format(
        width: u32,
        height: u32,
        fps: f32,
        pixel_format: SourcePixelFormat,
    ) -> anyhow::Result<(
        mpsc::UnboundedReceiver<Arc<RgbaImage>>,
        tokio::task::JoinHandle<()>,
    )> {
        let (tx, rx) = mpsc::unbounded_channel();
        let interval = std::time::Duration::from_secs_f32(1.0 / fps);

        let handle = tokio::spawn(async move {
            let mut elapsed: f32 = 0.0;
            let w = width as usize;
            let h = height as usize;
            let bar_w = w / 7;
            let colors = [
                [255u8, 255, 255],
                [255, 255, 0],
                [0, 255, 255],
                [0, 255, 0],
                [255, 0, 255],
                [255, 0, 0],
                [0, 0, 255],
            ];

            loop {
                tokio::time::sleep(interval).await;
                elapsed += 1.0 / fps;

                let t = elapsed;
                let mut pixels = vec![0u8; w * h * 4];

                for y in 0..h {
                    for x in 0..w {
                        let ci = (x / bar_w).min(6);
                        let [br, bg, bb] = colors[ci];
                        let offset = (t * 30.0 + (x + y) as f32 * 0.05).sin() * 20.0;
                        let wave = (t * 50.0 + x as f32 * 0.01).sin() * 0.15 + 0.85;
                        let idx = (y * w + x) * 4;
                        pixels[idx] = ((br as f32 - offset) * wave).clamp(0.0, 255.0) as u8;
                        pixels[idx + 1] =
                            ((bg as f32 + offset * 0.5) * wave).clamp(0.0, 255.0) as u8;
                        pixels[idx + 2] =
                            ((bb as f32 + offset * 0.7) * wave).clamp(0.0, 255.0) as u8;
                        pixels[idx + 3] = 255;
                    }
                }

                let center_x = w as f32 / 2.0;
                let center_y = h as f32 / 2.0;
                let skeleton: &[(usize, usize)] = &[
                    (0, 1),
                    (0, 2),
                    (1, 3),
                    (2, 4),
                    (5, 6),
                    (5, 7),
                    (6, 8),
                    (7, 9),
                    (8, 10),
                    (5, 11),
                    (6, 12),
                    (11, 12),
                    (11, 13),
                    (12, 14),
                    (13, 15),
                    (14, 16),
                ];
                let amplitude = (t * 1.5).sin() * 15.0;
                let keypoints: [[f32; 2]; 17] = [
                    [center_x, center_y - 80.0 + amplitude * 0.3],
                    [center_x - 15.0, center_y - 90.0 + amplitude * 0.2],
                    [center_x + 15.0, center_y - 90.0 + amplitude * 0.2],
                    [center_x - 25.0, center_y - 90.0 + amplitude * 0.1],
                    [center_x + 25.0, center_y - 90.0 + amplitude * 0.1],
                    [center_x - 25.0, center_y - 40.0 + amplitude * 0.5],
                    [center_x + 25.0, center_y - 40.0 + amplitude * 0.5],
                    [center_x - 40.0, center_y - 10.0 + amplitude * 0.7],
                    [center_x + 40.0, center_y - 10.0 + amplitude * 0.7],
                    [center_x - 50.0, center_y + 20.0 + amplitude * 0.9],
                    [center_x + 50.0, center_y + 20.0 + amplitude * 0.9],
                    [center_x - 20.0, center_y + 30.0 + amplitude * 0.4],
                    [center_x + 20.0, center_y + 30.0 + amplitude * 0.4],
                    [center_x - 20.0, center_y + 80.0 + amplitude * 0.5],
                    [center_x + 20.0, center_y + 80.0 + amplitude * 0.5],
                    [center_x - 20.0, center_y + 130.0 + amplitude * 0.6],
                    [center_x + 20.0, center_y + 130.0 + amplitude * 0.6],
                ];

                for &(a, b) in skeleton {
                    draw_line(
                        &mut pixels,
                        w,
                        h,
                        keypoints[a][0] as i32,
                        keypoints[a][1] as i32,
                        keypoints[b][0] as i32,
                        keypoints[b][1] as i32,
                        [0, 255, 100, 255],
                    );
                }
                for (i, kp) in keypoints.iter().enumerate() {
                    let color = if i == 0 {
                        [255, 100, 100, 255]
                    } else if (5..=10).contains(&i) {
                        [100, 255, 100, 255]
                    } else {
                        [100, 200, 255, 255]
                    };
                    draw_circle(&mut pixels, w, h, kp[0] as i32, kp[1] as i32, 5, color);
                }

                if pixel_format == SourcePixelFormat::Bgra {
                    rgba_to_bgra_inplace(&mut pixels);
                }

                let frame = RgbaImage::from_raw(width, height, pixels)
                    .expect("simulated frame size mismatch");

                if tx.send(Arc::new(frame)).is_err() {
                    break;
                }
            }
        });

        Ok((rx, handle))
    }
}

fn rgba_to_bgra_inplace(data: &mut [u8]) {
    for pixel in data.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
}

fn blend_channel(bg: u8, fg: u8, alpha: u8) -> u8 {
    let a = alpha as u16;
    (((bg as u16 * (255 - a) + fg as u16 * a) / 255).min(255)) as u8
}

fn draw_line(
    pixels: &mut [u8],
    w: usize,
    h: usize,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    color: [u8; 4],
) {
    let dx = (x2 - x1).abs();
    let dy = -(y2 - y1).abs();
    let sx = if x1 < x2 { 1 } else { -1 };
    let sy = if y1 < y2 { 1 } else { -1 };
    let mut err = dx + dy;
    let (mut x, mut y) = (x1, y1);
    loop {
        if x >= 0 && x < w as i32 && y >= 0 && y < h as i32 {
            let idx = (y as usize * w + x as usize) * 4;
            pixels[idx] = blend_channel(pixels[idx], color[0], color[3]);
            pixels[idx + 1] = blend_channel(pixels[idx + 1], color[1], color[3]);
            pixels[idx + 2] = blend_channel(pixels[idx + 2], color[2], color[3]);
            pixels[idx + 3] = 255;
        }
        if x == x2 && y == y2 {
            break;
        }
        let e2 = err * 2;
        if e2 >= dy {
            if x == x2 {
                break;
            }
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            if y == y2 {
                break;
            }
            err += dx;
            y += sy;
        }
    }
}

fn draw_circle(pixels: &mut [u8], w: usize, h: usize, cx: i32, cy: i32, r: i32, color: [u8; 4]) {
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy <= r * r {
                let px = cx + dx;
                let py = cy + dy;
                if px >= 0 && px < w as i32 && py >= 0 && py < h as i32 {
                    let idx = (py as usize * w + px as usize) * 4;
                    pixels[idx] = blend_channel(pixels[idx], color[0], color[3]);
                    pixels[idx + 1] = blend_channel(pixels[idx + 1], color[1], color[3]);
                    pixels[idx + 2] = blend_channel(pixels[idx + 2], color[2], color[3]);
                    pixels[idx + 3] = 255;
                }
            }
        }
    }
}
