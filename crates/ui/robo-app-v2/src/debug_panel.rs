use gpui::{App, Context, EventEmitter, FocusHandle, Focusable, Window, prelude::*};
use theme::ActiveTheme;
use ui::prelude::*;
use ui::{Button, Icon, IconName, IconSize, Label, LabelSize, h_flex, v_flex};

use crate::config::DebugConfig;

#[derive(Clone, Copy, PartialEq)]
enum DebugTab {
    Breakpoints,
    Variables,
    Console,
}

pub struct DebugPanel {
    focus_handle: FocusHandle,
    active_tab: DebugTab,
    config: DebugConfig,
}

impl DebugPanel {
    pub fn new(config: DebugConfig, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            active_tab: DebugTab::Breakpoints,
            config,
        }
    }
}

impl Focusable for DebugPanel {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
impl EventEmitter<()> for DebugPanel {}

impl Render for DebugPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors().clone();

        v_flex()
            .size_full()
            .bg(colors.panel_background)
            .child(render_tabs(self.active_tab, &colors, cx))
            .child(
                div()
                    .flex_1()
                    .overflow_hidden()
                    .when(self.active_tab == DebugTab::Breakpoints, |el| {
                        el.child(render_breakpoints_tab(&self.config.breakpoints, &colors))
                    })
                    .when(self.active_tab == DebugTab::Variables, |el| {
                        el.child(
                            v_flex()
                                .flex_1()
                                .p_2()
                                .child(
                                    Label::new("Variables")
                                        .size(LabelSize::Small)
                                        .color(Color::Muted),
                                )
                                .child(
                                    Label::new("No active debug session")
                                        .size(LabelSize::Small)
                                        .color(Color::Disabled),
                                ),
                        )
                    })
                    .when(self.active_tab == DebugTab::Console, |el| {
                        el.child(render_console_tab(&self.config.console, &colors))
                    }),
            )
    }
}

fn render_tabs(
    active: DebugTab,
    colors: &theme::ThemeColors,
    cx: &mut Context<DebugPanel>,
) -> impl IntoElement {
    h_flex()
        .w_full()
        .h(gpui::px(28.0))
        .min_h(gpui::px(28.0))
        .bg(colors.tab_bar_background)
        .border_b_1()
        .border_color(colors.border_variant)
        .child(tab_button(
            "Breakpoints",
            Some("5"),
            active == DebugTab::Breakpoints,
            DebugTab::Breakpoints,
            cx,
        ))
        .child(tab_button(
            "Variables",
            None,
            active == DebugTab::Variables,
            DebugTab::Variables,
            cx,
        ))
        .child(tab_button(
            "Console",
            None,
            active == DebugTab::Console,
            DebugTab::Console,
            cx,
        ))
}

fn tab_button(
    name: &str,
    badge: Option<&str>,
    active: bool,
    tab: DebugTab,
    cx: &mut Context<DebugPanel>,
) -> impl IntoElement {
    let label = if let Some(b) = badge {
        format!("{} {}", name, b)
    } else {
        name.to_string()
    };

    Button::new(format!("dbg-tab-{}", name), label)
        .label_size(LabelSize::Small)
        .color(if active { Color::Default } else { Color::Muted })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.active_tab = tab;
            cx.notify();
        }))
}

fn render_breakpoints_tab(
    breakpoints: &[crate::config::BreakpointEntry],
    colors: &theme::ThemeColors,
) -> impl IntoElement {
    v_flex()
        .flex_1()
        .overflow_hidden()
        .children(breakpoints.iter().map(|bp| {
            h_flex()
                .w_full()
                .h(gpui::px(26.0))
                .px_2()
                .items_center()
                .gap_1p5()
                .hover(|d| d.bg(colors.element_hover))
                .cursor_pointer()
                .child(
                    Icon::new(if bp.enabled {
                        IconName::DebugBreakpoint
                    } else {
                        IconName::DebugDisabledBreakpoint
                    })
                    .size(IconSize::XSmall)
                    .color(if bp.enabled {
                        Color::Error
                    } else {
                        Color::Disabled
                    }),
                )
                .child(
                    Label::new(format!("{}:{}", bp.file, bp.line))
                        .size(LabelSize::Small)
                        .color(if bp.enabled {
                            Color::Default
                        } else {
                            Color::Muted
                        }),
                )
                .child(div().flex_1())
                .when_some(bp.log_message.clone(), |el, msg| {
                    el.child(
                        Label::new(format!("log: {}", msg))
                            .size(LabelSize::XSmall)
                            .color(Color::Muted),
                    )
                })
                .when_some(bp.condition.clone(), |el, cond| {
                    el.child(
                        Label::new(format!("if {}", cond))
                            .size(LabelSize::XSmall)
                            .color(Color::Muted),
                    )
                })
        }))
}

fn render_console_tab(lines: &[String], colors: &theme::ThemeColors) -> impl IntoElement {
    v_flex()
        .flex_1()
        .overflow_hidden()
        .child(div().flex_1().p_2().children(lines.iter().map(|line| {
            if line.is_empty() {
                gpui::div().h(gpui::px(16.0)).into_any_element()
            } else if line.starts_with('>') {
                h_flex()
                    .child(
                        Label::new(line.clone())
                            .size(LabelSize::Small)
                            .color(Color::Accent),
                    )
                    .into_any_element()
            } else {
                h_flex()
                    .child(
                        Label::new(line.clone())
                            .size(LabelSize::Small)
                            .color(Color::Muted),
                    )
                    .into_any_element()
            }
        })))
        .child(
            h_flex()
                .w_full()
                .h(gpui::px(22.0))
                .px_2()
                .items_center()
                .bg(colors.tab_bar_background)
                .border_t_1()
                .border_color(colors.border_variant)
                .child(
                    Label::new("$ _")
                        .size(LabelSize::XSmall)
                        .color(Color::Muted),
                ),
        )
}
