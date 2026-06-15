use gpui::{App, Font, Pixels, px};
use theme::{ThemeSettingsProvider, UiDensity, set_theme_settings_provider};

struct MinimalThemeSettings;

impl ThemeSettingsProvider for MinimalThemeSettings {
    fn ui_font<'a>(&'a self, _cx: &'a App) -> &'a Font {
        static FONT: std::sync::LazyLock<Font> = std::sync::LazyLock::new(Font::default);
        &FONT
    }

    fn buffer_font<'a>(&'a self, _cx: &'a App) -> &'a Font {
        self.ui_font(_cx)
    }

    fn ui_font_size(&self, _cx: &App) -> Pixels {
        px(13.0)
    }

    fn buffer_font_size(&self, _cx: &App) -> Pixels {
        px(13.0)
    }

    fn ui_density(&self, _cx: &App) -> UiDensity {
        UiDensity::default()
    }
}

pub fn init(cx: &mut App) {
    set_theme_settings_provider(Box::new(MinimalThemeSettings), cx);
}
