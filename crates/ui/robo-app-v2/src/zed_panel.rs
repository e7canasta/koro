use gpui::prelude::*;
use ui::prelude::*;
use ui::{Icon, IconName, IconSize, Label, LabelSize, h_flex};

pub fn panel_filter_bar(placeholder: &str) -> impl IntoElement {
    h_flex()
        .w_full()
        .px_2()
        .py_1()
        .gap_1()
        .items_center()
        .child(
            Icon::new(IconName::MagnifyingGlass)
                .size(IconSize::XSmall)
                .color(Color::Muted),
        )
        .child(
            Label::new(placeholder)
                .size(LabelSize::Small)
                .color(Color::Muted),
        )
}
