use std::sync::Arc;

use image::RgbaImage;
use tokio::sync::mpsc;
use tracing::{info, warn};

use crate::{SourceConfig, SourcePixelFormat};

pub struct RtspSource;

impl RtspSource {
    pub async fn spawn(
        config: SourceConfig,
        width: u32,
        height: u32,
        fps: f32,
    ) -> anyhow::Result<(
        mpsc::UnboundedReceiver<Arc<RgbaImage>>,
        tokio::task::JoinHandle<()>,
    )> {
        Self::spawn_with_format(config, width, height, fps, SourcePixelFormat::Rgba).await
    }

    pub async fn spawn_with_format(
        config: SourceConfig,
        width: u32,
        height: u32,
        fps: f32,
        pixel_format: SourcePixelFormat,
    ) -> anyhow::Result<(
        mpsc::UnboundedReceiver<Arc<RgbaImage>>,
        tokio::task::JoinHandle<()>,
    )> {
        let (tx, rx) = mpsc::unbounded_channel();

        let handle = tokio::task::spawn_blocking(move || {
            if let Err(e) = rtsp_loop_sync(config, width, height, fps, pixel_format, tx) {
                warn!("rtsp loop exited: {}", e);
            }
        });

        Ok((rx, handle))
    }
}

fn build_ffmpeg_cmd(
    url: &str,
    width: u32,
    height: u32,
    fps: f32,
    pixel_format: SourcePixelFormat,
) -> std::process::Command {
    let mut cmd = std::process::Command::new("ffmpeg");

    let fps = fps.max(0.1);
    let filter = format!("fps={fps:.3},scale={width}:{height}:flags=fast_bilinear");

    cmd.args([
        "-rtsp_transport",
        "tcp",
        "-fflags",
        "nobuffer",
        "-flags",
        "low_delay",
        "-probesize",
        "32",
        "-analyzeduration",
        "0",
        "-i",
        url,
        "-an",
        "-vf",
        &filter,
        "-f",
        "rawvideo",
        "-pix_fmt",
        pixel_format.ffmpeg_name(),
        "-vsync",
        "drop",
        "-",
    ]);

    cmd.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());

    cmd
}

fn rtsp_loop_sync(
    config: SourceConfig,
    width: u32,
    height: u32,
    fps: f32,
    pixel_format: SourcePixelFormat,
    tx: mpsc::UnboundedSender<Arc<RgbaImage>>,
) -> anyhow::Result<()> {
    use std::io::Read;

    let url = if let (Some(user), Some(pass)) = (&config.username, &config.password) {
        if let Some(rest) = config.url.strip_prefix("rtsp://") {
            format!("rtsp://{}:{}@{}", user, pass, rest)
        } else {
            config.url.clone()
        }
    } else {
        config.url.clone()
    };

    let mut cmd = build_ffmpeg_cmd(&url, width, height, fps, pixel_format);
    info!(
        "spawning ffmpeg rtsp source at {}x{} {:.1}fps {}",
        width,
        height,
        fps,
        pixel_format.ffmpeg_name()
    );

    let mut child = cmd.spawn()?;
    let stdout = child.stdout.take().expect("stdout not available");

    let frame_size = (width * height * 4) as usize;

    let mut buf = Vec::with_capacity(frame_size * 2);
    let mut reader = std::io::BufReader::with_capacity(frame_size * 4, stdout);
    let mut tmp = vec![0u8; frame_size * 2];

    loop {
        match reader.read(&mut tmp) {
            Ok(0) => {
                warn!("ffmpeg pipe closed (EOF)");
                break;
            }
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);

                while buf.len() >= frame_size {
                    let frame_data: Vec<u8> = buf.drain(..frame_size).collect();

                    if let Some(img) = RgbaImage::from_raw(width, height, frame_data) {
                        if tx.send(Arc::new(img)).is_err() {
                            info!("rtsp receiver dropped, stopping");
                            let _ = child.kill();
                            return Ok(());
                        }
                    } else {
                        warn!(
                            "failed to create RgbaImage {}x{} from {} bytes",
                            width, height, frame_size
                        );
                    }
                }
            }
            Err(e) => {
                warn!("ffmpeg read error: {}", e);
                break;
            }
        }
    }

    let _ = child.kill();
    let _ = child.wait();
    Ok(())
}
