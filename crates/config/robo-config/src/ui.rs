use serde::Deserialize;
use std::collections::HashMap;

// ── UI Manifest (ui.toml) ──

#[derive(Debug, Clone, Deserialize)]
pub struct UiManifest {
    #[serde(default)]
    pub panels: HashMap<String, PanelDef>,
    #[serde(default)]
    pub toolbar: ToolbarConfig,
    #[serde(default)]
    pub statusbar: StatusBarConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PanelDef {
    pub enabled: bool,
    pub dock: DockPosition,
    pub priority: u32,
    pub icon: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DockPosition {
    Left,
    Right,
    Bottom,
}

// ── Top bar config (topbar.toml) ──

#[derive(Debug, Clone, Deserialize)]
pub struct TopbarConfig {
    pub menu: Vec<MenuDef>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MenuDef {
    pub id: String,
    pub label: String,
    pub trigger: MenuTrigger,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub entries: Vec<MenuEntryDef>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MenuTrigger {
    Icon,
    Label,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MenuEntryDef {
    #[serde(rename = "type")]
    pub entry_type: MenuEntryType,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub action: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MenuEntryType {
    Entry,
    Separator,
    Header,
}

// ── Statusbar config (within ui.toml) ──

#[derive(Debug, Clone, Deserialize)]
pub struct StatusBarConfig {
    #[serde(default = "default_true")]
    pub show_person_count: bool,
    #[serde(default = "default_true")]
    pub show_cursor_coords: bool,
}

fn default_true() -> bool {
    true
}

impl Default for StatusBarConfig {
    fn default() -> Self {
        Self {
            show_person_count: false,
            show_cursor_coords: true,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ToolbarConfig {
    #[serde(default = "default_toolbar_items")]
    pub items: Vec<String>,
}

fn default_toolbar_items() -> Vec<String> {
    vec![
        "status-dot".into(),
        "stream-label".into(),
        "|".into(),
        "play".into(),
        "stop".into(),
        "|".into(),
        "overlay-toggle".into(),
        "grid-toggle".into(),
        "zones-toggle".into(),
        "|".into(),
        "inference-toggle".into(),
        "body-parts-toggle".into(),
        "thermal-pose-toggle".into(),
        "|".into(),
        "zoom-out".into(),
        "zoom-fit".into(),
        "zoom-in".into(),
        "|".into(),
        "immersive-toggle".into(),
    ]
}

impl Default for ToolbarConfig {
    fn default() -> Self {
        Self {
            items: default_toolbar_items(),
        }
    }
}

impl ToolbarConfig {
    pub fn groups(&self) -> Vec<ToolbarGroup> {
        let mut groups: Vec<ToolbarGroup> = Vec::new();
        let mut current: Vec<String> = Vec::new();
        for item in &self.items {
            if item == "|" {
                if !current.is_empty() {
                    groups.push(ToolbarGroup {
                        items: std::mem::take(&mut current),
                    });
                }
            } else {
                current.push(item.clone());
            }
        }
        if !current.is_empty() {
            groups.push(ToolbarGroup { items: current });
        }
        groups
    }
}

#[derive(Debug, Clone)]
pub struct ToolbarGroup {
    pub items: Vec<String>,
}
