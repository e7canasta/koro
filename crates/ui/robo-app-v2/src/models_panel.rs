use gpui::{App, Context, EventEmitter, FocusHandle, Focusable, Window, prelude::*};
use theme::ActiveTheme;
use ui::prelude::*;
use ui::{Icon, IconName, IconSize, Label, LabelSize, h_flex, v_flex};

use crate::config::ModelsConfig;
use crate::zed_panel;

pub struct ModelsPanel {
    focus_handle: FocusHandle,
    config: ModelsConfig,
}

impl ModelsPanel {
    pub fn new(config: ModelsConfig, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            config,
        }
    }
}

impl Focusable for ModelsPanel {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<()> for ModelsPanel {}

impl Render for ModelsPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors().clone();

        v_flex()
            .size_full()
            .bg(colors.panel_background)
            .child(zed_panel::panel_filter_bar("Filter models…"))
            .child(
                div()
                    .flex_1()
                    .overflow_hidden()
                    .children(self.config.models.iter().map(|entry| {
                        let indent = gpui::px(20.0 * entry.depth as f32);
                        let icon = if entry.is_group {
                            IconName::Folder
                        } else {
                            IconName::FileCode
                        };
                        h_flex()
                            .w_full()
                            .h(gpui::px(26.0))
                            .px_2()
                            .pl(indent + gpui::px(8.0))
                            .items_center()
                            .gap_1p5()
                            .hover(|d| d.bg(colors.element_hover))
                            .cursor_pointer()
                            .child(Icon::new(icon).size(IconSize::XSmall).color(Color::Muted))
                            .child(Label::new(entry.name.clone()).size(LabelSize::Small).color(
                                if entry.is_group {
                                    Color::Default
                                } else {
                                    Color::Muted
                                },
                            ))
                    })),
            )
    }
}
