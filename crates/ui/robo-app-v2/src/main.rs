use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui::*;
use robo_workspace_v2::Workspace;
use theme::LoadThemes;

mod app;
mod assets;
mod command_bar;
mod config;
mod debug_panel;
pub(crate) mod detection_panel;
mod detection_render;
mod editor_surface;
mod filters_panel;
mod logs_panel;
mod models_panel;
mod session;
mod status_display;
mod statusbar;
mod stream_session;
mod streams_panel;
mod studio_panel;
mod theme_jetbrains_light;
mod theme_provider;
mod titlebar;
mod viewers;
mod zed_panel;

fn main() {
    let assets_dir = std::env::var("ROBO_ASSETS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../github-editors/zed/assets"
            ))
        });

    eprintln!("[robo-v2] assets dir: {}", assets_dir.display());
    if assets_dir.join("icons").exists() {
        eprintln!("[robo-v2] assets OK — icons/ found");
    } else {
        eprintln!("[robo-v2] WARNING: icons/ not found under assets dir");
    }

    let platform = gpui_platform::current_platform(false);
    let application = Application::new_inaccessible(platform)
        .with_assets(assets::FileAssetSource::new(assets_dir));

    application.run(|cx: &mut App| {
        cx.activate(true);

        theme::init(LoadThemes::JustBase, cx);
        theme_provider::init(cx);

        // Swap to light theme
        let global_theme = theme::GlobalTheme::new(
            Arc::new(theme_jetbrains_light::jetbrains_light()),
            theme::default_icon_theme(),
        );
        cx.set_global(global_theme);

        let workspace_handle: Rc<RefCell<Option<Entity<Workspace>>>> = Rc::new(RefCell::new(None));

        // ── Action handlers ──
        cx.on_action({
            move |_: &titlebar::Quit, cx: &mut App| {
                cx.quit();
            }
        });

        cx.on_action({
            let wh = workspace_handle.clone();
            move |_: &titlebar::ToggleLeftPanel, cx: &mut App| {
                if let Some(ref ws) = *wh.borrow() {
                    ws.update(cx, |ws, cx| ws.toggle_left(cx));
                }
            }
        });

        cx.on_action({
            let wh = workspace_handle.clone();
            move |_: &titlebar::ToggleRightPanel, cx: &mut App| {
                if let Some(ref ws) = *wh.borrow() {
                    ws.update(cx, |ws, cx| ws.toggle_right(cx));
                }
            }
        });

        cx.on_action({
            let wh = workspace_handle.clone();
            move |_: &titlebar::ToggleBottomPanel, cx: &mut App| {
                if let Some(ref ws) = *wh.borrow() {
                    ws.update(cx, |ws, cx| ws.toggle_bottom(cx));
                }
            }
        });

        let workspace_name = crate::config::RoboConfig::resolve_config_dir()
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("robo-102")
            .to_string();
        let window_title = format!("{} — Robo Vision Pipeline", workspace_name);

        let window_options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1280.0), px(800.0)),
                cx,
            ))),
            titlebar: Some(TitlebarOptions {
                title: Some(window_title.into()),
                ..Default::default()
            }),
            ..Default::default()
        };

        cx.open_window(window_options, |window, cx| {
            let wh = workspace_handle.clone();
            cx.new(|cx| app::RoboApp::new(wh, window, cx))
        })
        .unwrap();
    });
}
