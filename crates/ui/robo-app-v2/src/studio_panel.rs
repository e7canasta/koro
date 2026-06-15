use gpui::{App, Context, EventEmitter, FocusHandle, Focusable, Window, prelude::*};
use theme::ActiveTheme;
use ui::prelude::*;
use ui::{Icon, IconName, IconSize, Label, LabelSize, h_flex, v_flex};

const CONVERSATION: &[(&str, MessageRole)] = &[
    (
        "How can I improve the inference speed of my vision pipeline?",
        MessageRole::User,
    ),
    (
        "Looking at your configuration:\n  model=yolov8-large\n  batch_size=1\n  precision=fp32\n  input_size=1920×1080\n\nI can see several opportunities for improvement.",
        MessageRole::Assistant,
    ),
    ("What would you recommend?", MessageRole::User),
    (
        "1. Batch size: 1 → 8 for GPU utilization\n2. Precision: fp32 → fp16 (~2× speed)\n3. Input: 1920×1080 → 960×540 (4× fewer pixels)\n4. Model: yolov8-large → yolov8-nano (5× faster, 90% accuracy)\n\nCombined: ~10-15× speedup possible.",
        MessageRole::Assistant,
    ),
];

#[derive(Clone, Copy)]
enum MessageRole {
    User,
    Assistant,
}

pub struct StudioPanel {
    focus_handle: FocusHandle,
}

impl StudioPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
        }
    }
}

impl Focusable for StudioPanel {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<()> for StudioPanel {}

impl Render for StudioPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors().clone();

        v_flex()
            .size_full()
            .bg(colors.panel_background)
            .child(toolbar(&colors))
            .child(
                div()
                    .flex_1()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .p_2()
                    .gap_3()
                    .children(CONVERSATION.iter().map(|(text, role)| match role {
                        MessageRole::User => render_user_bubble(text, &colors).into_any_element(),
                        MessageRole::Assistant => render_assistant(text).into_any_element(),
                    })),
            )
            .child(input_bar(&colors))
    }
}

fn toolbar(colors: &theme::ThemeColors) -> impl IntoElement {
    h_flex()
        .w_full()
        .h(gpui::px(28.0))
        .bg(colors.tab_bar_background)
        .border_b_1()
        .border_color(colors.border_variant)
        .items_center()
        .justify_between()
        .px_2()
        .child(
            h_flex()
                .gap_1p5()
                .items_center()
                .child(
                    Icon::new(IconName::ZedAssistant)
                        .size(IconSize::Small)
                        .color(Color::Accent),
                )
                .child(
                    Label::new("Assistant")
                        .size(LabelSize::Small)
                        .color(Color::Default),
                )
                .child(
                    Icon::new(IconName::ChevronDown)
                        .size(IconSize::XSmall)
                        .color(Color::Muted),
                ),
        )
        .child(
            h_flex().gap_1().items_center().child(
                Icon::new(IconName::Plus)
                    .size(IconSize::Small)
                    .color(Color::Muted),
            ),
        )
}

fn render_user_bubble(text: &str, colors: &theme::ThemeColors) -> impl IntoElement {
    h_flex().w_full().justify_end().child(
        v_flex()
            .max_w(gpui::px(280.0))
            .bg(colors.element_background)
            .rounded_md()
            .border_1()
            .border_color(colors.border_variant)
            .px_2()
            .py_1()
            .child(
                Label::new(text.to_string())
                    .size(LabelSize::Small)
                    .color(Color::Default),
            ),
    )
}

fn render_assistant(text: &str) -> impl IntoElement {
    h_flex().w_full().child(
        Label::new(text.to_string())
            .size(LabelSize::Small)
            .color(Color::Default),
    )
}

fn input_bar(colors: &theme::ThemeColors) -> impl IntoElement {
    h_flex()
        .w_full()
        .border_t_1()
        .border_color(colors.border_variant)
        .px_2()
        .py_1p5()
        .items_center()
        .gap_2()
        .bg(colors.tab_bar_background)
        .child(
            h_flex().flex_1().gap_1().child(
                Label::new("Type a message…")
                    .size(LabelSize::Small)
                    .color(Color::Muted),
            ),
        )
        .child(
            h_flex()
                .gap_1()
                .items_center()
                .child(
                    Label::new("1024/4096")
                        .size(LabelSize::XSmall)
                        .color(Color::Muted),
                )
                .child(
                    Icon::new(IconName::ArrowUp)
                        .size(IconSize::Small)
                        .color(Color::Accent),
                ),
        )
}
