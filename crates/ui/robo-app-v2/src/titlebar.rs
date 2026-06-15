use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, Window, WindowControlArea, actions,
    prelude::*, px,
};
use theme::ActiveTheme;
use ui::prelude::*;
use ui::{
    Button, ContextMenu, IconButton, IconButtonShape, IconName, IconSize, LabelSize, PopoverMenu,
    Tooltip, h_flex,
};

use crate::config::{MenuDef, MenuEntryType, MenuTrigger, TopbarConfig};

actions!(
    titlebar,
    [Quit, ToggleLeftPanel, ToggleRightPanel, ToggleBottomPanel]
);

pub struct TitleBar {
    focus_handle: FocusHandle,
    topbar: TopbarConfig,
}

impl TitleBar {
    pub fn new(topbar: TopbarConfig, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            topbar,
        }
    }

    pub fn height(window: &Window) -> gpui::Pixels {
        if cfg!(target_os = "windows") {
            px(32.0)
        } else {
            (1.75 * window.rem_size()).max(px(34.0))
        }
    }
}

impl Focusable for TitleBar {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<()> for TitleBar {}

impl Render for TitleBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors().clone();
        let active = window.is_window_active();

        let bg = if active {
            colors.title_bar_background
        } else {
            colors.title_bar_inactive_background
        };

        let menus: Vec<_> = self.topbar.menu.iter().map(|m| render_menu(m)).collect();

        h_flex()
            .w_full()
            .h(Self::height(window))
            .bg(bg)
            .border_b_1()
            .border_color(colors.border)
            .items_center()
            .justify_between()
            .child(
                h_flex()
                    .h_full()
                    .min_w(px(180.0))
                    .items_center()
                    .gap_2()
                    .pl_2()
                    .children(menus),
            )
            .child(
                h_flex()
                    .h_full()
                    .flex_1()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                h_flex()
                    .h_full()
                    .flex_shrink_0()
                    .items_center()
                    .child(render_window_controls(window, cx)),
            )
    }
}

fn render_menu(def: &MenuDef) -> PopoverMenu<ContextMenu> {
    let menu_id = def.id.clone();
    let label = def.label.clone();
    let entries: Vec<_> = def.entries.clone();
    let trigger_type = def.trigger.clone();
    let trigger_id = format!("{}-trigger", def.id);
    let icon = def.icon.clone();

    let mut popover = PopoverMenu::new(menu_id);

    popover = popover.menu(move |window, cx| {
        Some(ContextMenu::build(window, cx, |menu, _, _| {
            let mut menu = menu;
            for entry in &entries {
                match entry.entry_type {
                    MenuEntryType::Header => {
                        menu = menu.header(entry.label.clone());
                    }
                    MenuEntryType::Separator => {
                        menu = menu.separator();
                    }
                    MenuEntryType::Entry => {
                        let action = entry.action.clone();
                        menu = menu.entry(entry.label.clone(), None, {
                            let a = action.clone();
                            move |_, cx| {
                                dispatch_named(a.as_deref().unwrap_or(""), cx);
                            }
                        });
                    }
                }
            }
            menu
        }))
    });

    match trigger_type {
        MenuTrigger::Icon if icon == "Menu" => {
            popover = popover.trigger(
                IconButton::new("app-menu-trigger", IconName::Menu)
                    .shape(IconButtonShape::Square)
                    .icon_size(IconSize::Small)
                    .icon_color(Color::Muted)
                    .tooltip(Tooltip::text(label)),
            );
        }
        _ => {
            popover = popover.trigger(
                Button::new(trigger_id, label.clone())
                    .label_size(LabelSize::Small)
                    .color(Color::Muted),
            );
        }
    }

    popover.anchor(gpui::Anchor::TopLeft)
}

fn dispatch_named(action: &str, cx: &mut App) {
    match action {
        "quit" => cx.quit(),
        "toggle_left_panel" => cx.dispatch_action(&ToggleLeftPanel),
        "toggle_right_panel" => cx.dispatch_action(&ToggleRightPanel),
        "toggle_bottom_panel" => cx.dispatch_action(&ToggleBottomPanel),
        _ => {}
    }
}

fn render_window_controls(_window: &mut Window, _cx: &mut Context<TitleBar>) -> impl IntoElement {
    h_flex()
        .h_full()
        .items_center()
        .gap(px(2.0))
        .child(
            IconButton::new("window-minimize", IconName::GenericMinimize)
                .shape(IconButtonShape::Square)
                .icon_size(IconSize::Small)
                .icon_color(Color::Muted)
                .tooltip(Tooltip::text("Minimize"))
                .on_click(|_, window, _| window.minimize_window()),
        )
        .child(
            IconButton::new("window-maximize", IconName::GenericMaximize)
                .shape(IconButtonShape::Square)
                .icon_size(IconSize::Small)
                .icon_color(Color::Muted)
                .tooltip(Tooltip::text("Maximize"))
                .on_click(|_, window, _| window.zoom_window()),
        )
        .child(
            IconButton::new("window-close", IconName::GenericClose)
                .shape(IconButtonShape::Square)
                .icon_size(IconSize::Small)
                .icon_color(Color::Muted)
                .tooltip(Tooltip::text("Close"))
                .on_click(|_, _, cx| cx.quit()),
        )
}
