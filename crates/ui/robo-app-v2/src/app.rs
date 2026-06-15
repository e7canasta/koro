use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Window, prelude::*,
};
use robo_workspace_v2::Workspace;
use ui::IconName;
use ui::prelude::*;

use crate::config::{DockPosition, ProjectConfigExt, RoboConfig};
use crate::{
    debug_panel, detection_panel, editor_surface, filters_panel, logs_panel, models_panel,
    statusbar, stream_session, streams_panel, studio_panel, titlebar,
};

pub struct RoboApp {
    workspace: Entity<Workspace>,
    #[allow(dead_code)]
    stream_session: Entity<stream_session::StreamSession>,
    #[allow(dead_code)]
    editor_surface: Entity<editor_surface::EditorSurface>,
    focus_handle: FocusHandle,
}

impl RoboApp {
    #[allow(dead_code)]
    pub fn workspace(&self) -> &Entity<Workspace> {
        &self.workspace
    }

    pub fn new(
        workspace_handle: Rc<RefCell<Option<Entity<Workspace>>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let config = RoboConfig::resolved().expect("Failed to load config");

        let workspace = cx.new(|cx| Workspace::new(window, cx));
        let stream_session =
            cx.new(|cx| stream_session::StreamSession::new(config.project.clone(), cx));
        workspace_handle.replace(Some(workspace.clone()));

        let wh = workspace_handle.clone();
        let overlay_config = config.project.overlay.clone();
        let focus_zones = config.project.resolve_focus_zones();
        let editor_surface = cx.new(|cx| {
            editor_surface::EditorSurface::new(
                stream_session.clone(),
                wh.clone(),
                overlay_config,
                focus_zones,
                config.ui.toolbar.clone(),
                config.ui.statusbar.clone(),
                cx,
            )
        });

        workspace.update(cx, |ws, cx| {
            ws.set_titlebar(
                cx.new(|cx| titlebar::TitleBar::new(config.topbar.clone(), cx))
                    .into(),
            );
            ws.set_center(editor_surface.clone().into());

            // ── Panels — driven by UiManifest ──
            let mut panels: Vec<_> = config.ui.panels.iter().collect();
            panels.sort_by_key(|(_, def)| def.priority);

            for (panel_id, def) in panels {
                if !def.enabled {
                    continue;
                }
                if panel_id == "detections" {
                    continue;
                }
                let icon = icon_from_str(&def.icon);
                let Some(view) = make_panel(panel_id, &config, cx) else {
                    continue;
                };
                match def.dock {
                    DockPosition::Left => ws.add_left_panel(view, panel_id, icon),
                    DockPosition::Right => ws.add_right_panel(view, panel_id, icon),
                    DockPosition::Bottom => ws.add_bottom_panel(view, panel_id, icon),
                }
            }

            if let Some(det_def) = config.ui.panels.get("detections") {
                if det_def.enabled {
                    let icon = icon_from_str(&det_def.icon);
                    let view: AnyView = cx
                        .new(|cx| detection_panel::DetectionPanel::new(editor_surface.clone(), cx))
                        .into();
                    match det_def.dock {
                        DockPosition::Left => ws.add_left_panel(view, "detections", icon),
                        DockPosition::Right => ws.add_right_panel(view, "detections", icon),
                        DockPosition::Bottom => ws.add_bottom_panel(view, "detections", icon),
                    }
                }
            }

            ws.set_status_bar(
                cx.new(|cx| statusbar::StatusBar::new(wh, editor_surface.clone(), cx))
                    .into(),
            );
        });

        Self {
            workspace,
            stream_session,
            editor_surface,
            focus_handle: cx.focus_handle(),
        }
    }
}

fn make_panel(panel_id: &str, config: &RoboConfig, cx: &mut Context<Workspace>) -> Option<AnyView> {
    match panel_id {
        "streams" => Some(
            cx.new(|cx| {
                streams_panel::StreamsPanel::new(config.project.clone(), config.streams.clone(), cx)
            })
            .into(),
        ),
        "models" => Some(
            cx.new(|cx| models_panel::ModelsPanel::new(config.models.clone(), cx))
                .into(),
        ),
        "studio" => Some(cx.new(|cx| studio_panel::StudioPanel::new(cx)).into()),
        "filters" => Some(
            cx.new(|cx| filters_panel::FiltersPanel::new(config.filters.clone(), cx))
                .into(),
        ),
        "debug" => Some(
            cx.new(|cx| debug_panel::DebugPanel::new(config.debug.clone(), cx))
                .into(),
        ),
        "logs" => Some(cx.new(|cx| logs_panel::LogsPanel::new(cx)).into()),
        _ => None,
    }
}

fn icon_from_str(s: &str) -> Option<IconName> {
    match s {
        "PlayFilled" => Some(IconName::PlayFilled),
        "AiZed" => Some(IconName::AiZed),
        "ZedAssistant" => Some(IconName::ZedAssistant),
        "Filter" => Some(IconName::Filter),
        "Debug" => Some(IconName::Debug),
        "TerminalAlt" => Some(IconName::TerminalAlt),
        _ => None,
    }
}

impl Focusable for RoboApp {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<()> for RoboApp {}

impl Render for RoboApp {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.workspace.clone())
    }
}
