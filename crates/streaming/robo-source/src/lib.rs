mod rtsp;
mod simulated;

use std::sync::Arc;

use image::RgbaImage;
use tokio::sync::mpsc;

pub use rtsp::RtspSource;
pub use simulated::SimulatedSource;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourcePixelFormat {
    Rgba,
    Bgra,
}

impl SourcePixelFormat {
    pub fn ffmpeg_name(self) -> &'static str {
        match self {
            SourcePixelFormat::Rgba => "rgba",
            SourcePixelFormat::Bgra => "bgra",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SourceConfig {
    pub url: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub low_latency: bool,
}

impl SourceConfig {
    pub fn from_url(url: &str) -> Self {
        let (url, username, password) = parse_rtsp_credentials(url);
        Self {
            url,
            username,
            password,
            low_latency: true,
        }
    }

    pub fn is_rtsp(&self) -> bool {
        self.url.starts_with("rtsp://")
    }

    pub fn is_simulated(&self) -> bool {
        self.url.is_empty() || self.url == "simulated"
    }
}

fn parse_rtsp_credentials(url: &str) -> (String, Option<String>, Option<String>) {
    if let Some(rest) = url.strip_prefix("rtsp://") {
        if let Some(at_pos) = rest.find('@') {
            let user_pass = &rest[..at_pos];
            let remaining = &rest[at_pos + 1..];
            if let Some(colon_pos) = user_pass.find(':') {
                return (
                    format!("rtsp://{}", remaining),
                    Some(user_pass[..colon_pos].to_string()),
                    Some(user_pass[colon_pos + 1..].to_string()),
                );
            }
            return (
                format!("rtsp://{}", remaining),
                Some(user_pass.to_string()),
                None,
            );
        }
    }
    (url.to_string(), None, None)
}

pub async fn create_source(
    config: &SourceConfig,
    width: u32,
    height: u32,
    fps: f32,
) -> anyhow::Result<(
    mpsc::UnboundedReceiver<Arc<RgbaImage>>,
    tokio::task::JoinHandle<()>,
)> {
    create_source_with_format(config, width, height, fps, SourcePixelFormat::Rgba).await
}

pub async fn create_source_with_format(
    config: &SourceConfig,
    width: u32,
    height: u32,
    fps: f32,
    pixel_format: SourcePixelFormat,
) -> anyhow::Result<(
    mpsc::UnboundedReceiver<Arc<RgbaImage>>,
    tokio::task::JoinHandle<()>,
)> {
    // The transport keeps RgbaImage for v1 compatibility. Callers requesting
    // BGRA must treat the raw image bytes as BGRA, not semantic RGBA pixels.
    if config.is_simulated() {
        SimulatedSource::spawn_with_format(width, height, fps, pixel_format)
    } else if config.is_rtsp() {
        RtspSource::spawn_with_format(config.clone(), width, height, fps, pixel_format).await
    } else {
        anyhow::bail!("unsupported source URL: {}", config.url);
    }
}
