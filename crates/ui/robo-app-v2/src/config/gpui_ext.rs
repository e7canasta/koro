use gpui::hsla;
use robo_config::{GridSystemConfig, ProjectConfig, StreamKind, StreamSourceConfig, StreamStatus};
use robo_overlay_canvas::{FocusZoneRender, GridRenderConfig, GridStyle, r8_to_hsla};
use robo_spatial::{FocusZone, GridCellId, GridSpatialConfig};

// ── Resolved stream source (GPUI-aware: includes GridRenderConfig) ──

#[derive(Debug, Clone)]
pub struct ResolvedStreamSource {
    #[allow(dead_code)]
    pub id: String,
    pub label: String,
    #[allow(dead_code)]
    pub kind: StreamKind,
    #[allow(dead_code)]
    pub enabled: bool,
    pub is_active: bool,
    pub preview_fps: Option<f32>,
    pub decode_size: Option<(u32, u32)>,
    #[allow(dead_code)]
    pub resolved_uri: Option<String>,
    pub redacted_detail: String,
    pub status: StreamStatus,
    pub overlay_enabled: bool,
    #[allow(dead_code)]
    pub grid: Option<GridRenderConfig>,
}

impl ResolvedStreamSource {
    pub fn display_name(&self) -> String {
        if self.is_active {
            format!("{}  • active", self.label)
        } else {
            self.label.clone()
        }
    }
}

// ── GPUI-aware grid color parsing ──

pub(crate) fn parse_grid_color_gpui(hex: &str) -> Option<gpui::Hsla> {
    let [r, g, b, a] = robo_config::parse_grid_color(hex)?;
    Some(r8_to_hsla(r, g, b, a))
}

// ── StreamSourceConfig extension ──

pub trait StreamSourceConfigExt {
    fn resolved(
        &self,
        active_stream: Option<&str>,
        all_grids: &[GridSystemConfig],
    ) -> ResolvedStreamSource;
    #[allow(dead_code)]
    fn to_stream_descriptor(&self) -> Option<robo_contracts::StreamDescriptor>;
}

impl StreamSourceConfigExt for StreamSourceConfig {
    fn resolved(
        &self,
        active_stream: Option<&str>,
        all_grids: &[GridSystemConfig],
    ) -> ResolvedStreamSource {
        let resolved_uri = self
            .uri_env
            .as_deref()
            .and_then(|var| {
                std::env::var(var)
                    .ok()
                    .filter(|value| !value.trim().is_empty())
            })
            .or_else(|| self.uri.clone().filter(|value| !value.trim().is_empty()));

        let missing_secret = self.uri_env.as_ref().is_some_and(|var| {
            std::env::var(var)
                .map(|value| value.trim().is_empty())
                .unwrap_or(true)
        }) && self.uri.is_none();

        let detail = match (&self.uri_env, &resolved_uri, &self.uri) {
            (Some(var), Some(uri), _) => {
                format!(
                    "{} · ${} · {}",
                    self.kind.label(),
                    var,
                    robo_config::redact_uri(uri)
                )
            }
            (Some(var), None, _) => format!("{} · ${} missing", self.kind.label(), var),
            (None, Some(uri), _) => {
                format!("{} · {}", self.kind.label(), robo_config::redact_uri(uri))
            }
            (None, None, _) => format!("{} · not configured", self.kind.label()),
        };

        let status = if !self.enabled {
            StreamStatus::Offline
        } else if missing_secret || resolved_uri.is_none() {
            StreamStatus::Missing
        } else {
            StreamStatus::Online
        };

        let resolved_grid = self
            .grid
            .as_deref()
            .and_then(|id| all_grids.iter().enumerate().find(|(_, g)| g.id == id))
            .map(|(i, gs)| gs.to_grid_config(i as u8));

        ResolvedStreamSource {
            id: self.id.clone(),
            label: self.label.clone(),
            kind: self.kind,
            enabled: self.enabled,
            is_active: active_stream == Some(self.id.as_str()),
            preview_fps: self.preview_fps,
            decode_size: self.decode_width.zip(self.decode_height),
            resolved_uri,
            redacted_detail: detail,
            status,
            overlay_enabled: self.overlay_enabled,
            grid: resolved_grid,
        }
    }

    fn to_stream_descriptor(&self) -> Option<robo_contracts::StreamDescriptor> {
        let resolved = self.resolved(None, &[]);
        let uri = resolved.resolved_uri?;
        Some(robo_contracts::StreamDescriptor {
            id: robo_config::stream_id_from_config_id(&self.id),
            label: self.label.clone(),
            uri,
            target_preview_fps: self.preview_fps.unwrap_or_else(default_preview_fps),
        })
    }
}

// ── ProjectConfig extension ──

pub trait ProjectConfigExt {
    fn resolved_streams(&self) -> Vec<ResolvedStreamSource>;
    fn resolve_focus_zones(&self) -> Vec<FocusZoneRender>;
}

impl ProjectConfigExt for ProjectConfig {
    fn resolved_streams(&self) -> Vec<ResolvedStreamSource> {
        self.streams
            .iter()
            .map(|stream| stream.resolved(self.active_stream(), &self.grids))
            .collect()
    }

    fn resolve_focus_zones(&self) -> Vec<FocusZoneRender> {
        self.focus
            .iter()
            .filter_map(|fc| {
                let cells: Vec<GridCellId> = fc
                    .cells
                    .iter()
                    .filter_map(|s| GridCellId::from_str(s).ok())
                    .collect();
                if cells.is_empty() {
                    return None;
                }
                let color =
                    parse_grid_color_gpui(&fc.color).unwrap_or_else(|| hsla(0.0, 0.8, 0.5, 0.18));
                let label = if fc.label.is_empty() {
                    fc.id.clone()
                } else {
                    fc.label.clone()
                };
                Some(FocusZoneRender {
                    zone: FocusZone {
                        id: fc.id.clone(),
                        label,
                        cells,
                    },
                    color,
                })
            })
            .collect()
    }
}

// ── GridSystemConfig extension ──

pub trait GridSystemConfigExt {
    fn to_grid_config(&self, grid_id: u8) -> GridRenderConfig;
}

impl GridSystemConfigExt for GridSystemConfig {
    fn to_grid_config(&self, grid_id: u8) -> GridRenderConfig {
        let spatial = GridSpatialConfig {
            grid_id,
            cell_size: self.cell_size,
            levels: if self.levels.is_empty() {
                vec![32, 64, 128, 256, 512]
            } else {
                self.levels.clone()
            },
            encode_level: self.encode_level.unwrap_or(0),
        };
        GridRenderConfig {
            spatial,
            style: GridStyle::Square,
            color: parse_grid_color_gpui(&self.color).unwrap_or_default(),
        }
    }
}

#[allow(dead_code)]
fn default_preview_fps() -> f32 {
    6.0
}
