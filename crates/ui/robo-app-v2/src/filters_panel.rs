use gpui::{App, Context, EventEmitter, FocusHandle, Focusable, Window, prelude::*};
use theme::ActiveTheme;
use ui::prelude::*;
use ui::{Icon, IconName, IconSize, Label, LabelSize, h_flex, v_flex};

use crate::config::FiltersConfig;

pub struct FiltersPanel {
    focus_handle: FocusHandle,
    config: FiltersConfig,
}

impl FiltersPanel {
    pub fn new(config: FiltersConfig, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            config,
        }
    }
}

impl Focusable for FiltersPanel {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<()> for FiltersPanel {}

impl Render for FiltersPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors().clone();

        v_flex().size_full().bg(colors.panel_background).child(
            div()
                .flex_1()
                .overflow_hidden()
                .p_2()
                .child(section_label("Confidence Threshold"))
                .child(confidence_bar(self.config.confidence, &colors))
                .child(gpui::div().h(gpui::px(12.0)))
                .child(section_label("Object Classes"))
                .child(class_list(&self.config.classes, &colors))
                .child(gpui::div().h(gpui::px(12.0)))
                .child(section_label("Temporal Smoothing"))
                .child(radio_list(
                    &self.config.smoothing,
                    self.config.smoothing_active,
                    &colors,
                )),
        )
    }
}

fn section_label(name: &str) -> impl IntoElement {
    h_flex().w_full().h(gpui::px(22.0)).px_1().child(
        Label::new(name.to_string())
            .size(LabelSize::XSmall)
            .color(Color::Muted),
    )
}

fn confidence_bar(value: f32, colors: &theme::ThemeColors) -> impl IntoElement {
    let pct = (value * 100.0) as i32;
    v_flex().w_full().px_1().gap_1().child(
        h_flex()
            .w_full()
            .items_center()
            .gap_2()
            .child(Label::new("0%").size(LabelSize::XSmall).color(Color::Muted))
            .child(
                div()
                    .flex_1()
                    .h(gpui::px(4.0))
                    .bg(colors.element_active)
                    .rounded_full()
                    .child(
                        div()
                            .h_full()
                            .rounded_full()
                            .bg(colors.icon_accent)
                            .w(gpui::px(4.0))
                            .flex_none(),
                    ),
            )
            .child(
                Label::new(format!("{}%", pct))
                    .size(LabelSize::Small)
                    .color(Color::Muted),
            ),
    )
}

fn class_list(
    classes: &[crate::config::FilterClass],
    colors: &theme::ThemeColors,
) -> impl IntoElement {
    let selected = classes.iter().filter(|c| c.checked).count();
    v_flex()
        .w_full()
        .child(
            h_flex().w_full().px_1().py_0p5().child(
                Label::new(format!("{} selected", selected))
                    .size(LabelSize::XSmall)
                    .color(Color::Muted),
            ),
        )
        .children(classes.iter().map(|class| {
            h_flex()
                .w_full()
                .px_1()
                .py_0p5()
                .gap_1p5()
                .items_center()
                .hover(|d| d.bg(colors.element_hover))
                .cursor_pointer()
                .child(
                    Icon::new(if class.checked {
                        IconName::Check
                    } else {
                        IconName::XCircle
                    })
                    .size(IconSize::XSmall)
                    .color(if class.checked {
                        Color::Accent
                    } else {
                        Color::Disabled
                    }),
                )
                .child(Label::new(class.name.clone()).size(LabelSize::Small).color(
                    if class.checked {
                        Color::Default
                    } else {
                        Color::Muted
                    },
                ))
        }))
}

fn radio_list(
    options: &[crate::config::SmoothingOption],
    active: usize,
    colors: &theme::ThemeColors,
) -> impl IntoElement {
    v_flex()
        .w_full()
        .children(options.iter().enumerate().map(|(i, opt)| {
            let is_active = i == active;
            h_flex()
                .w_full()
                .px_1()
                .py_0p5()
                .gap_1p5()
                .items_center()
                .hover(|d| d.bg(colors.element_hover))
                .cursor_pointer()
                .child(
                    Icon::new(if is_active {
                        IconName::Circle
                    } else {
                        IconName::Dash
                    })
                    .size(IconSize::XSmall)
                    .color(if is_active {
                        Color::Accent
                    } else {
                        Color::Muted
                    }),
                )
                .child(
                    Label::new(opt.name.clone())
                        .size(LabelSize::Small)
                        .color(if is_active {
                            Color::Default
                        } else {
                            Color::Muted
                        }),
                )
        }))
}
