mod list_state;
mod tabs;

use std::collections::HashMap;

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window, prelude::*,
};
use theme::ActiveTheme;
use ui::prelude::*;
use ui::{LabelSize, h_flex, v_flex};

use crate::editor_surface::EditorSurface;

use list_state::DetectionListState;
use tabs::{group_by_class, render_classes_tab, render_detections_tab, render_focus_tab};

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum DetectionTab {
    Detections,
    Classes,
    Focus,
}

pub struct DetectionPanel {
    focus_handle: FocusHandle,
    editor: Entity<EditorSurface>,
    _editor_observer: Subscription,
    pub(crate) active_tab: DetectionTab,
    pub(crate) class_visibility: HashMap<String, bool>,
    pub(crate) list_state: DetectionListState,
}

impl DetectionPanel {
    pub fn new(editor: Entity<EditorSurface>, cx: &mut Context<Self>) -> Self {
        let editor_observer = cx.observe(&editor, |_, _, cx| cx.notify());
        Self {
            focus_handle: cx.focus_handle(),
            editor,
            _editor_observer: editor_observer,
            active_tab: DetectionTab::Detections,
            class_visibility: HashMap::new(),
            list_state: DetectionListState::default(),
        }
    }
}

impl Focusable for DetectionPanel {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<()> for DetectionPanel {}

impl Render for DetectionPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors().clone();
        let status = self.editor.read(cx).active_status(cx);
        let editor = self.editor.clone();

        self.list_state.update(&status.detections);

        let grouped = group_by_class(&status.detections);
        let detection_count = status.detections.len();
        let class_count = grouped.len();
        let focus_dim_active = editor.read(cx).is_focus_dim_active(cx);

        v_flex()
            .size_full()
            .bg(colors.panel_background)
            .child(render_tab_bar(
                self.active_tab,
                detection_count,
                class_count,
                &colors,
                cx,
            ))
            .child(
                div()
                    .flex_1()
                    .overflow_hidden()
                    .when(self.active_tab == DetectionTab::Detections, |el| {
                        el.child(render_detections_tab(
                            &status,
                            &self.list_state,
                            &colors,
                            cx,
                        ))
                    })
                    .when(self.active_tab == DetectionTab::Classes, |el| {
                        el.child(render_classes_tab(
                            &grouped,
                            &mut self.class_visibility,
                            editor.clone(),
                            &colors,
                        ))
                    })
                    .when(self.active_tab == DetectionTab::Focus, |el| {
                        el.child(render_focus_tab(&colors, focus_dim_active, editor, cx))
                    }),
            )
    }
}

// ── Tab bar ──────────────────────────────────────

fn render_tab_bar(
    active: DetectionTab,
    detection_count: usize,
    class_count: usize,
    colors: &theme::ThemeColors,
    cx: &mut Context<DetectionPanel>,
) -> impl IntoElement {
    h_flex()
        .w_full()
        .h(gpui::px(28.0))
        .min_h(gpui::px(28.0))
        .bg(colors.tab_bar_background)
        .border_b_1()
        .border_color(colors.border_variant)
        .child(tab_button(
            "Detecciones",
            Some(&detection_count.to_string()),
            active == DetectionTab::Detections,
            DetectionTab::Detections,
            cx,
        ))
        .child(tab_button(
            "Clases",
            Some(&class_count.to_string()),
            active == DetectionTab::Classes,
            DetectionTab::Classes,
            cx,
        ))
        .child(tab_button(
            "Foco",
            None,
            active == DetectionTab::Focus,
            DetectionTab::Focus,
            cx,
        ))
}

fn tab_button(
    name: &str,
    badge: Option<&str>,
    active: bool,
    tab: DetectionTab,
    cx: &mut Context<DetectionPanel>,
) -> impl IntoElement {
    let label = if let Some(b) = badge {
        format!("{} · {}", name, b)
    } else {
        name.to_string()
    };

    ui::Button::new(format!("det-tab-{}", name.to_lowercase()), label)
        .label_size(LabelSize::Small)
        .color(if active { Color::Default } else { Color::Muted })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.active_tab = tab;
            cx.notify();
        }))
}
