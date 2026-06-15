use serde::Deserialize;

// ── Streams config ──

#[derive(Debug, Clone, Deserialize)]
pub struct StreamsConfig {
    #[serde(default)]
    pub active: Vec<StreamEntry>,
    #[serde(default)]
    pub recordings: Vec<String>,
    #[serde(default)]
    pub shared: Vec<StreamEntry>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StreamEntry {
    pub name: String,
    pub status: StreamStatus,
    #[serde(default)]
    pub fps: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StreamStatus {
    Online,
    Buffering,
    Offline,
    Missing,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StreamSourceConfig {
    pub id: String,
    pub label: String,
    pub kind: StreamKind,
    #[serde(default)]
    pub uri: Option<String>,
    #[serde(default)]
    pub uri_env: Option<String>,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub preview_fps: Option<f32>,
    #[serde(default)]
    pub decode_width: Option<u32>,
    #[serde(default)]
    pub decode_height: Option<u32>,
    #[serde(default)]
    #[allow(dead_code)]
    pub tags: Vec<String>,
    #[serde(default = "default_overlay_enabled")]
    pub overlay_enabled: bool,
    #[serde(default)]
    pub grid: Option<String>,
}

fn default_enabled() -> bool {
    true
}

fn default_overlay_enabled() -> bool {
    false
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StreamKind {
    Rtsp,
    File,
    Simulated,
}

impl StreamKind {
    pub fn label(self) -> &'static str {
        match self {
            StreamKind::Rtsp => "RTSP",
            StreamKind::File => "File",
            StreamKind::Simulated => "Simulated",
        }
    }
}

pub fn redact_uri(uri: &str) -> String {
    let Some(scheme_end) = uri.find("://") else {
        return uri.to_string();
    };
    let authority_start = scheme_end + 3;
    let rest = &uri[authority_start..];
    let authority_end = rest.find('/').unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let Some(at_pos) = authority.rfind('@') else {
        return uri.to_string();
    };

    format!(
        "{}://***:***@{}{}",
        &uri[..scheme_end],
        &authority[at_pos + 1..],
        &rest[authority_end..]
    )
}

pub fn stream_id_from_config_id(id: &str) -> robo_contracts::StreamId {
    let uuid_val = uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, id.as_bytes());
    robo_contracts::StreamId::from_uuid(uuid_val)
}
