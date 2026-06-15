use gpui::AnyElement;
use ui::prelude::*;
use ui::{Icon, IconName, IconSize};

use crate::stream_session::StreamRunState;

pub(crate) fn status_dot(status: StreamRunState, pulse: bool) -> AnyElement {
    let icon_name = if status == StreamRunState::Live && pulse {
        IconName::Circle
    } else {
        IconName::SquareDot
    };
    let color = status_color(status);
    match icon_name {
        IconName::Circle => Icon::new(IconName::Circle).size(IconSize::XSmall).color(color).into_any_element(),
        IconName::SquareDot => Icon::new(IconName::SquareDot).size(IconSize::XSmall).color(color).into_any_element(),
        _ => Icon::new(IconName::SquareDot).size(IconSize::XSmall).color(color).into_any_element(),
    }
}

pub(crate) fn status_label(status: StreamRunState) -> &'static str {
    match status {
        StreamRunState::Missing => "missing",
        StreamRunState::Configured => "configured",
        StreamRunState::Starting => "connecting",
        StreamRunState::Live => "live",
        StreamRunState::Stopping => "stopping",
        StreamRunState::Error => "error",
    }
}

pub(crate) fn status_color(status: StreamRunState) -> Color {
    match status {
        StreamRunState::Live => Color::Created,
        StreamRunState::Configured | StreamRunState::Starting | StreamRunState::Stopping => {
            Color::Warning
        }
        StreamRunState::Missing => Color::Disabled,
        StreamRunState::Error => Color::Error,
    }
}
