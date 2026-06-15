use gpui::{App, Context, EventEmitter, FocusHandle, Focusable, Window, prelude::*};
use theme::ActiveTheme;
use ui::prelude::*;
use ui::{Icon, IconName, IconSize, Label, LabelSize, h_flex, v_flex};

use crate::config::{
    ProjectConfig, ProjectConfigExt, ResolvedStreamSource, StreamStatus, StreamsConfig,
};
use crate::zed_panel;

pub struct StreamsPanel {
    focus_handle: FocusHandle,
    project: ProjectConfig,
    config: StreamsConfig,
}

impl StreamsPanel {
    pub fn new(project: ProjectConfig, config: StreamsConfig, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            project,
            config,
        }
    }
}

impl Focusable for StreamsPanel {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<()> for StreamsPanel {}

impl Render for StreamsPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors().clone();
        let project_streams = self.project.resolved_streams();
        let has_project_streams = !project_streams.is_empty();
        let project_title = format!("Project Streams · {}", self.project.name());

        v_flex()
            .size_full()
            .bg(colors.panel_background)
            .child(zed_panel::panel_filter_bar("Filter streams…"))
            .child(
                div()
                    .flex_1()
                    .overflow_hidden()
                    .when(has_project_streams, |el| {
                        el.child(section_header(&project_title, project_streams.len()))
                            .children(
                                project_streams
                                    .iter()
                                    .map(|entry| project_stream_row(entry, &colors)),
                            )
                    })
                    .when(!has_project_streams, |el| {
                        el.child(section_header("Active Streams", self.config.active.len()))
                            .children(self.config.active.iter().map(|entry| {
                                stream_row(entry.status, &entry.name, entry.fps, &colors)
                            }))
                    })
                    .child(gpui::div().h(gpui::px(4.0)))
                    .child(section_header(
                        "Recent Recordings",
                        self.config.recordings.len(),
                    ))
                    .children(self.config.recordings.iter().map(|name| {
                        h_flex()
                            .w_full()
                            .h(gpui::px(26.0))
                            .px_2()
                            .items_center()
                            .gap_1p5()
                            .hover(|d| d.bg(colors.element_hover))
                            .cursor_pointer()
                            .child(
                                Icon::new(IconName::PlayFilled)
                                    .size(IconSize::XSmall)
                                    .color(Color::Muted),
                            )
                            .child(
                                Label::new(name.clone())
                                    .size(LabelSize::Small)
                                    .color(Color::Muted),
                            )
                    }))
                    .child(gpui::div().h(gpui::px(4.0)))
                    .child(section_header("Shared Streams", self.config.shared.len()))
                    .children(
                        self.config
                            .shared
                            .iter()
                            .map(|entry| stream_row(entry.status, &entry.name, entry.fps, &colors)),
                    ),
            )
    }
}

fn project_stream_row(
    stream: &ResolvedStreamSource,
    colors: &theme::ThemeColors,
) -> impl IntoElement {
    let label = stream.display_name();
    let detail = stream.redacted_detail.clone();
    let decode = stream
        .decode_size
        .map(|(w, h)| format!(" · {}x{}", w, h))
        .unwrap_or_default();

    h_flex()
        .w_full()
        .h(gpui::px(34.0))
        .px_2()
        .items_center()
        .gap_1p5()
        .hover(|d| d.bg(colors.element_hover))
        .cursor_pointer()
        .child(status_dot(stream.status))
        .child(
            v_flex()
                .flex_1()
                .overflow_hidden()
                .child(Label::new(label).size(LabelSize::Small).color(
                    if stream.status == StreamStatus::Offline {
                        Color::Disabled
                    } else {
                        Color::Default
                    },
                ))
                .child(
                    Label::new(format!("{detail}{decode}"))
                        .size(LabelSize::XSmall)
                        .color(if stream.status == StreamStatus::Missing {
                            Color::Warning
                        } else {
                            Color::Muted
                        }),
                ),
        )
        .when_some(stream.preview_fps, |el, fps| {
            el.child(
                Label::new(format!("{:.0} fps", fps))
                    .size(LabelSize::XSmall)
                    .color(Color::Muted),
            )
        })
}

fn stream_row(
    status: StreamStatus,
    name: &str,
    fps: Option<f32>,
    colors: &theme::ThemeColors,
) -> impl IntoElement {
    h_flex()
        .w_full()
        .h(gpui::px(26.0))
        .px_2()
        .items_center()
        .gap_1p5()
        .hover(|d| d.bg(colors.element_hover))
        .cursor_pointer()
        .child(status_dot(status))
        .child(Label::new(name.to_string()).size(LabelSize::Small).color(
            if status == StreamStatus::Offline {
                Color::Disabled
            } else {
                Color::Default
            },
        ))
        .when_some(fps, |el, fps| {
            el.child(div().flex_1()).child(
                Label::new(format!("{:.0} fps", fps))
                    .size(LabelSize::XSmall)
                    .color(Color::Muted),
            )
        })
}

fn section_header(title: &str, count: usize) -> impl IntoElement {
    h_flex()
        .w_full()
        .h(gpui::px(22.0))
        .px_2()
        .items_center()
        .gap_1()
        .child(
            Icon::new(IconName::ChevronDown)
                .size(IconSize::XSmall)
                .color(Color::Muted),
        )
        .child(
            Label::new(title.to_string())
                .size(LabelSize::XSmall)
                .color(Color::Muted),
        )
        .child(
            Label::new(count.to_string())
                .size(LabelSize::XSmall)
                .color(Color::Disabled),
        )
}

fn status_dot(status: StreamStatus) -> impl IntoElement {
    let color = match status {
        StreamStatus::Online => Color::Created,
        StreamStatus::Buffering => Color::Warning,
        StreamStatus::Offline => Color::Disabled,
        StreamStatus::Missing => Color::Warning,
    };
    Icon::new(IconName::SquareDot)
        .size(IconSize::XSmall)
        .color(color)
}
