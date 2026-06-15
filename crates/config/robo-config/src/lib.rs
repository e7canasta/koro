mod body_parts;
mod engine;
mod grids;
mod project;
mod scene;
mod streams;
mod ui;

use std::path::{Path, PathBuf};

use serde::Deserialize;

pub use body_parts::*;
pub use engine::*;
pub use grids::*;
pub use project::*;
pub use scene::*;
pub use streams::*;
pub use ui::*;

// ── Master config ──

#[derive(Debug, Clone)]
pub struct RoboConfig {
    pub ui: UiManifest,
    pub topbar: TopbarConfig,
    pub project: ProjectConfig,
    pub streams: StreamsConfig,
    pub models: ModelsConfig,
    pub filters: FiltersConfig,
    pub debug: DebugConfig,
}

impl RoboConfig {
    /// Load configs from a `.robo/` directory inside a workspace.
    pub fn load(robo_dir: &Path) -> Result<Self, anyhow::Error> {
        let ui: UiManifest = toml::from_str(&std::fs::read_to_string(robo_dir.join("ui.toml"))?)?;
        let topbar: TopbarConfig =
            toml::from_str(&std::fs::read_to_string(robo_dir.join("topbar.toml"))?)?;
        let project: ProjectConfig = read_optional_toml(&robo_dir.join("project.toml"))?;
        let streams: StreamsConfig = toml::from_str(&std::fs::read_to_string(
            robo_dir.join("panels/streams.toml"),
        )?)?;
        let models: ModelsConfig = toml::from_str(&std::fs::read_to_string(
            robo_dir.join("panels/models.toml"),
        )?)?;
        let filters: FiltersConfig = toml::from_str(&std::fs::read_to_string(
            robo_dir.join("panels/filters.toml"),
        )?)?;
        let debug: DebugConfig = toml::from_str(&std::fs::read_to_string(
            robo_dir.join("panels/debug.toml"),
        )?)?;
        Ok(Self {
            ui,
            topbar,
            project,
            streams,
            models,
            filters,
            debug,
        })
    }

    /// Resolve the active config home following JetBrains-style hierarchy:
    ///
    ///   1. `$ROBO_HOME` env var  →  `<ROBO_HOME>/.robo/`
    ///   2. `./.robo/` in CWD     →  local workspace override
    ///   3. `configs_template/`   →  bundled factory defaults
    ///
    /// Returns the `.robo/` directory path and loads it.
    pub fn resolved() -> Result<Self, anyhow::Error> {
        let robo_dir = Self::resolve_config_dir();
        Self::load(&robo_dir)
    }

    /// Resolve just the `.robo/` directory path (public for diagnostics).
    pub fn resolve_config_dir() -> PathBuf {
        // 1. $ROBO_HOME env var — workspace root containing .robo/
        if let Ok(home) = std::env::var("ROBO_HOME") {
            let robo_path = PathBuf::from(&home).join(".robo");
            if robo_path.exists() {
                return robo_path;
            }
        }

        // 2. ./.robo/ in current working directory
        if let Ok(cwd) = std::env::current_dir() {
            let local_robo = cwd.join(".robo");
            if local_robo.exists() {
                return local_robo;
            }
        }

        // 3. Bundled factory defaults
        let cargo_manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        cargo_manifest.join("../../../configs_template")
    }
}

fn read_optional_toml<T>(path: &Path) -> Result<T, anyhow::Error>
where
    T: for<'de> Deserialize<'de> + Default,
{
    if path.exists() {
        Ok(toml::from_str(&std::fs::read_to_string(path)?)?)
    } else {
        Ok(T::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use robo_contracts::GeometryRule;

    #[test]
    fn redacts_userinfo_from_rtsp_uri() {
        assert_eq!(
            streams::redact_uri("rtsp://admin:secret@192.168.2.64:554/Streaming/Channels/102"),
            "rtsp://***:***@192.168.2.64:554/Streaming/Channels/102"
        );
    }

    #[test]
    fn parses_project_streams() {
        let toml = r#"
            [project]
            name = "demo"
            active_stream = "cam-sub"

            [[streams]]
            id = "cam-sub"
            label = "Camera Sub"
            kind = "rtsp"
            uri_env = "ROBO_RTSP_CAMERA_SUB"
            preview_fps = 3.0
        "#;

        let project: ProjectConfig = toml::from_str(toml).unwrap();
        assert_eq!(project.name(), "demo");
        assert_eq!(project.streams.len(), 1);
        assert_eq!(project.active_stream(), Some("cam-sub"));
    }

    #[test]
    fn loads_factory_and_robo_stream_configs() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let factory = manifest_dir.join("../../../configs_template");
        let workspace = manifest_dir.join("../../../workspaces/robo_stream/.robo");

        let factory_config = RoboConfig::load(&factory).unwrap();
        assert_eq!(factory_config.project.name(), "factory-default");
        assert!(!factory_config.project.streams.is_empty());

        let workspace_config = RoboConfig::load(&workspace).unwrap();
        assert_eq!(workspace_config.project.name(), "robo_stream");
        assert_eq!(
            workspace_config.project.active_stream(),
            Some("nvr-cam-sub")
        );
        assert_eq!(workspace_config.project.streams.len(), 3);
    }

    #[test]
    fn engine_config_parses_inference() {
        let toml = r#"
            [engine.inference]
            model_path = "models/yolov8.onnx"
            confidence = 0.6
        "#;

        let project: ProjectConfig = toml::from_str(toml).unwrap();
        let inf = project.engine.inference.unwrap();
        assert_eq!(inf.model_path.as_deref(), Some("models/yolov8.onnx"));
        assert!((inf.confidence - 0.6).abs() < 0.001);
    }

    #[test]
    fn engine_config_defaults_to_none() {
        let toml = r#"
            [project]
            name = "no-engine"
        "#;

        let project: ProjectConfig = toml::from_str(toml).unwrap();
        assert!(project.engine.inference.is_none());
        assert!(project.engine.mana_bus.is_none());
        assert!(project.engine.geometry.is_none());
        assert!(project.engine.annotation.is_none());
    }

    #[test]
    fn engine_config_parses_mana_bus_defaults() {
        let toml = r#"
            [engine.mana_bus]
            enabled = true
            node_id = "cam_north"
        "#;

        let project: ProjectConfig = toml::from_str(toml).unwrap();
        let mana_bus = project.engine.mana_bus.unwrap();
        assert!(mana_bus.enabled);
        assert_eq!(mana_bus.node_id, "cam_north");
        assert!(mana_bus.subscribe_detections);
        assert!(mana_bus.subscribe_poses);
        assert!(mana_bus.subscribe_segments);
        assert_eq!(mana_bus.poll_ms, 16);
        assert_eq!(mana_bus.stale_after_ms, 500);
        assert_eq!(mana_bus.hold_last_ms, 2000);
    }

    #[test]
    fn zone_def_to_geometry_rule() {
        let zone = ZoneDef {
            id: "door".into(),
            label: "Door Region".into(),
            vertices: vec![[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]],
            enabled: true,
        };

        let rule = zone.to_geometry_rule();
        match rule {
            GeometryRule::Zone(poly) => {
                assert_eq!(poly.label, "Door Region");
                assert_eq!(poly.vertices.len(), 4);
                assert!(poly.enabled);
            }
            _ => panic!("expected Zone rule"),
        }
    }

    #[test]
    fn zone_def_uses_id_as_label_when_empty() {
        let zone = ZoneDef {
            id: "zone-1".into(),
            label: String::new(),
            vertices: vec![[0.0, 0.0], [0.5, 0.0], [0.5, 0.5]],
            enabled: true,
        };

        let rule = zone.to_geometry_rule();
        match rule {
            GeometryRule::Zone(poly) => {
                assert_eq!(poly.label, "zone-1");
            }
            _ => panic!("expected Zone rule"),
        }
    }
}
