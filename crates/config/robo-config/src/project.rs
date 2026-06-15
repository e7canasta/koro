use serde::Deserialize;

use crate::engine::EngineConfig;
use crate::grids::FocusZoneConfig;
use crate::streams::StreamSourceConfig;

// ── Project config (project.toml) ──

#[derive(Debug, Clone, Deserialize)]
pub struct ProjectConfig {
    #[serde(default)]
    pub project: ProjectMeta,
    #[serde(default)]
    pub grids: Vec<crate::grids::GridSystemConfig>,
    #[serde(default)]
    pub streams: Vec<StreamSourceConfig>,
    #[serde(default)]
    #[allow(dead_code)]
    pub engines: EngineProfilesConfig,
    #[serde(default)]
    pub overlay: OverlayConfig,
    #[serde(default)]
    pub focus: Vec<FocusZoneConfig>,
    #[serde(default)]
    pub engine: EngineConfig,
}

impl Default for ProjectConfig {
    fn default() -> Self {
        Self {
            project: ProjectMeta::default(),
            grids: Vec::new(),
            streams: Vec::new(),
            engines: EngineProfilesConfig::default(),
            overlay: OverlayConfig::default(),
            focus: Vec::new(),
            engine: EngineConfig::default(),
        }
    }
}

impl ProjectConfig {
    pub fn name(&self) -> &str {
        if self.project.name.is_empty() {
            "untitled"
        } else {
            &self.project.name
        }
    }

    pub fn active_stream(&self) -> Option<&str> {
        self.project.active_stream.as_deref()
    }

    pub fn default_preview_fps(&self) -> f32 {
        self.engines.stream.default_preview_fps
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProjectMeta {
    #[serde(default = "default_project_name")]
    pub name: String,
    #[serde(default)]
    pub active_stream: Option<String>,
}

impl Default for ProjectMeta {
    fn default() -> Self {
        Self {
            name: default_project_name(),
            active_stream: None,
        }
    }
}

fn default_project_name() -> String {
    "untitled".into()
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct EngineProfilesConfig {
    #[serde(default)]
    #[allow(dead_code)]
    pub stream: EngineStreamConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EngineStreamConfig {
    #[serde(default = "default_preview_fps")]
    #[allow(dead_code)]
    pub default_preview_fps: f32,
    #[serde(default = "default_reconnect_ms")]
    #[allow(dead_code)]
    pub reconnect_ms: u64,
}

impl Default for EngineStreamConfig {
    fn default() -> Self {
        Self {
            default_preview_fps: default_preview_fps(),
            reconnect_ms: default_reconnect_ms(),
        }
    }
}

fn default_preview_fps() -> f32 {
    6.0
}

fn default_reconnect_ms() -> u64 {
    1_500
}

// ── Overlay config ──

#[derive(Debug, Clone, Deserialize)]
pub struct OverlayConfig {
    #[serde(default = "default_overlay_fade_ms")]
    pub grid_fade_ms: u64,
    #[serde(default = "default_overlay_fade_ms")]
    pub overlay_fade_ms: u64,
    #[serde(default = "default_grid_pulse_ms")]
    pub grid_pulse_ms: u64,
    #[serde(default = "default_focus_dim_opacity")]
    pub focus_dim_opacity: f32,
    #[serde(default = "default_focus_dim_color")]
    pub focus_dim_color: String,
}

fn default_overlay_fade_ms() -> u64 {
    200
}
fn default_grid_pulse_ms() -> u64 {
    250
}
fn default_focus_dim_opacity() -> f32 {
    0.40
}
fn default_focus_dim_color() -> String {
    "#000000".into()
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            grid_fade_ms: default_overlay_fade_ms(),
            overlay_fade_ms: default_overlay_fade_ms(),
            grid_pulse_ms: default_grid_pulse_ms(),
            focus_dim_opacity: default_focus_dim_opacity(),
            focus_dim_color: default_focus_dim_color(),
        }
    }
}

// ── Models config ──

#[derive(Debug, Clone, Deserialize)]
pub struct ModelsConfig {
    pub models: Vec<ModelEntry>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModelEntry {
    pub name: String,
    #[serde(default)]
    pub depth: usize,
    #[serde(default)]
    pub is_group: bool,
}

// ── Filters config ──

#[derive(Debug, Clone, Deserialize)]
pub struct FiltersConfig {
    pub confidence: f32,
    pub classes: Vec<FilterClass>,
    pub smoothing: Vec<SmoothingOption>,
    pub smoothing_active: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FilterClass {
    pub name: String,
    #[serde(default)]
    pub checked: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SmoothingOption {
    pub name: String,
}

// ── Debug config ──

#[derive(Debug, Clone, Deserialize)]
pub struct DebugConfig {
    #[serde(default)]
    pub breakpoints: Vec<BreakpointEntry>,
    #[serde(default)]
    pub console: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BreakpointEntry {
    pub file: String,
    pub line: u32,
    #[serde(default)]
    pub enabled: bool,
    pub log_message: Option<String>,
    pub condition: Option<String>,
}
