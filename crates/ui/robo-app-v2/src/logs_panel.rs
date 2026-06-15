use gpui::{App, Context, EventEmitter, FocusHandle, Focusable, Window, prelude::*};
use theme::ActiveTheme;
use ui::prelude::*;
use ui::{Icon, IconName, IconSize, Label, LabelSize, h_flex, v_flex};

const LOG_LINES: &[(&str, LogLevel)] = &[
    ("robo-102 v2 — starting up...", LogLevel::Info),
    ("GPU device: NVIDIA RTX 4090 (24 GB)", LogLevel::Info),
    ("Loading model: vision_pipeline.onnx", LogLevel::Info),
    ("Model loaded in 2.34s", LogLevel::Info),
    (
        "Stream main-camera opened (1920×1080 @ 30fps)",
        LogLevel::Info,
    ),
    (
        "Stream depth-sensor opened (640×480 @ 15fps)",
        LogLevel::Info,
    ),
    ("Pipeline initialized — ready", LogLevel::Success),
    (
        "Thermal camera disconnected — retrying...",
        LogLevel::Warning,
    ),
    ("Thermal camera reconnected", LogLevel::Success),
    ("", LogLevel::Info),
    (
        ">>> All streams active. Waiting for requests.",
        LogLevel::Accent,
    ),
];

#[derive(Clone, Copy)]
enum LogLevel {
    Info,
    Warning,
    Success,
    Accent,
}

pub struct LogsPanel {
    focus_handle: FocusHandle,
}

impl LogsPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
        }
    }
}

impl Focusable for LogsPanel {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<()> for LogsPanel {}

impl Render for LogsPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors().clone();

        v_flex()
            .size_full()
            .bg(colors.panel_background)
            .child(
                div()
                    .flex_1()
                    .overflow_hidden()
                    .p_2()
                    .children(LOG_LINES.iter().map(|(line, level)| {
                        let color = match level {
                            LogLevel::Info => Color::Muted,
                            LogLevel::Warning => Color::Warning,
                            LogLevel::Success => Color::Created,
                            LogLevel::Accent => Color::Accent,
                        };
                        Label::new(line.to_string())
                            .size(LabelSize::Small)
                            .color(color)
                    })),
            )
            .child(
                h_flex()
                    .w_full()
                    .h(gpui::px(24.0))
                    .border_t_1()
                    .border_color(colors.border_variant)
                    .px_2()
                    .items_center()
                    .bg(colors.tab_bar_background)
                    .gap_1()
                    .child(
                        Icon::new(IconName::ChevronRight)
                            .size(IconSize::XSmall)
                            .color(Color::Accent),
                    )
                    .child(Label::new("$ _").size(LabelSize::Small).color(Color::Muted)),
            )
    }
}
