use gpui::{FontStyle, FontWeight, HighlightStyle, WindowBackgroundAppearance, hsla};
use std::sync::Arc;
use theme::{
    AccentColors, Appearance, PlayerColors, StatusColors, SyntaxTheme, SystemColors, Theme,
    ThemeColors, ThemeStyles,
};

pub fn jetbrains_light() -> Theme {
    let transparent = hsla(0.0, 0.0, 0.0, 0.0);
    let accent = hsla(207.0 / 360.0, 0.67, 0.45, 1.0);

    // ── IntelliJ Light text scale ──
    let text = hsla(0.0, 0.0, 0.031, 1.0);
    let text_muted = hsla(0.0, 0.0, 0.361, 1.0);
    let text_placeholder = hsla(0.0, 0.0, 0.60, 1.0);
    let text_disabled = hsla(0.0, 0.0, 0.69, 1.0);

    // ── IntelliJ Light icon scale ──
    let icon_primary = hsla(0.0, 0.0, 0.361, 1.0);
    let icon_muted = hsla(0.0, 0.0, 0.60, 1.0);
    let icon_disabled = hsla(0.0, 0.0, 0.69, 1.0);

    // ── Surfaces ──
    let bg = hsla(0.0, 0.0, 0.949, 1.0);
    let surface_bg = hsla(0.0, 0.0, 0.925, 1.0);
    let elevated_bg = hsla(0.0, 0.0, 0.98, 1.0);
    let element_bg = hsla(0.0, 0.0, 0.937, 1.0);
    let element_hover = hsla(0.0, 0.0, 0.91, 1.0);
    let element_active = hsla(0.0, 0.0, 0.847, 1.0);
    let element_selected = hsla(0.0, 0.0, 0.847, 1.0);
    let element_disabled = hsla(0.0, 0.0, 0.94, 1.0);

    // ── Panels & chrome ──
    let panel_bg = hsla(0.0, 0.0, 0.929, 1.0);
    let toolbar_bg = hsla(0.0, 0.0, 0.929, 1.0);
    let tab_bar_bg = bg;
    let tab_inactive_bg = hsla(0.0, 0.0, 0.925, 1.0);
    let tab_active_bg = hsla(0.0, 0.0, 1.0, 1.0);
    let status_bar_bg = hsla(210.0 / 360.0, 0.038, 0.796, 1.0);
    let title_bar_bg = hsla(210.0 / 360.0, 0.029, 0.867, 1.0);
    let title_bar_inactive_bg = hsla(240.0 / 360.0, 0.028, 0.927, 1.0);

    // ── Borders ──
    let border = hsla(0.0, 0.0, 0.82, 1.0);
    let border_variant = hsla(0.0, 0.0, 0.902, 1.0);
    let border_focused = accent;
    let border_selected = accent;
    let border_disabled = hsla(0.0, 0.0, 0.87, 1.0);

    // ── Editor ──
    let editor_bg = hsla(0.0, 0.0, 1.0, 1.0);
    let editor_gutter_bg = hsla(0.0, 0.0, 1.0, 1.0);
    let editor_active_line_bg = accent.opacity(0.08);
    let editor_line_number = hsla(0.0, 0.0, 0.627, 1.0);
    let editor_active_line_number = accent;
    let editor_invisible = hsla(0.0, 0.0, 0.78, 1.0);
    let scrollbar_thumb_bg = hsla(0.0, 0.0, 0.0, 0.18);
    let scrollbar_thumb_border = hsla(0.0, 0.0, 0.6, 0.15);

    // ── Status colors ──
    let green = hsla(112.0 / 360.0, 0.413, 0.375, 1.0);
    let red = hsla(3.0 / 360.0, 0.613, 0.567, 1.0);
    let orange = hsla(42.0 / 360.0, 0.82, 0.47, 1.0);

    let green_bg = hsla(112.0 / 360.0, 0.413, 0.92, 1.0);
    let red_bg = hsla(3.0 / 360.0, 0.613, 0.94, 1.0);
    let orange_bg = hsla(42.0 / 360.0, 0.82, 0.94, 1.0);
    let green_border = hsla(112.0 / 360.0, 0.413, 0.78, 1.0);
    let orange_border = hsla(42.0 / 360.0, 0.82, 0.88, 1.0);

    let colors = ThemeColors {
        border,
        border_variant,
        border_focused,
        border_selected,
        border_transparent: transparent,
        border_disabled,
        elevated_surface_background: elevated_bg,
        surface_background: surface_bg,
        background: bg,
        element_background: element_bg,
        element_hover,
        element_active,
        element_selected,
        element_disabled,
        element_selection_background: accent.opacity(0.25),
        drop_target_background: accent.opacity(0.08),
        drop_target_border: accent,
        ghost_element_background: transparent,
        ghost_element_hover: element_hover.opacity(0.5),
        ghost_element_active: element_active.opacity(0.5),
        ghost_element_selected: element_selected.opacity(0.5),
        ghost_element_disabled: transparent,
        text,
        text_muted,
        text_placeholder,
        text_disabled,
        text_accent: accent,
        icon: icon_primary,
        icon_muted,
        icon_disabled,
        icon_placeholder: icon_muted,
        icon_accent: accent,
        debugger_accent: red,
        status_bar_background: status_bar_bg,
        title_bar_background: title_bar_bg,
        title_bar_inactive_background: title_bar_inactive_bg,
        toolbar_background: toolbar_bg,
        tab_bar_background: tab_bar_bg,
        tab_inactive_background: tab_inactive_bg,
        tab_active_background: tab_active_bg,
        search_match_background: accent.opacity(0.25),
        search_active_match_background: orange.opacity(0.4),
        panel_background: panel_bg,
        panel_focused_border: accent,
        panel_indent_guide: element_hover.opacity(0.6),
        panel_indent_guide_hover: element_active.opacity(0.6),
        panel_indent_guide_active: element_active.opacity(0.8),
        panel_overlay_background: surface_bg,
        panel_overlay_hover: element_hover,
        pane_focused_border: accent,
        pane_group_border: border,
        scrollbar_thumb_background: scrollbar_thumb_bg,
        scrollbar_thumb_hover_background: hsla(0.0, 0.0, 0.0, 0.28),
        scrollbar_thumb_active_background: hsla(0.0, 0.0, 0.0, 0.36),
        scrollbar_thumb_border: scrollbar_thumb_border,
        scrollbar_track_background: transparent,
        scrollbar_track_border: border_variant,
        minimap_thumb_background: scrollbar_thumb_bg.opacity(0.7),
        minimap_thumb_hover_background: hsla(0.0, 0.0, 0.0, 0.38),
        minimap_thumb_active_background: hsla(0.0, 0.0, 0.0, 0.46),
        minimap_thumb_border: transparent,
        editor_foreground: text,
        editor_background: editor_bg,
        editor_gutter_background: editor_gutter_bg,
        editor_subheader_background: panel_bg,
        editor_active_line_background: editor_active_line_bg,
        editor_highlighted_line_background: accent.opacity(0.08),
        editor_debugger_active_line_background: orange.opacity(0.24),
        editor_line_number,
        editor_active_line_number,
        editor_hover_line_number: text,
        editor_invisible,
        editor_wrap_guide: border.opacity(0.4),
        editor_active_wrap_guide: border.opacity(0.6),
        editor_indent_guide: border_variant.opacity(0.5),
        editor_indent_guide_active: border.opacity(0.8),
        editor_document_highlight_read_background: accent.opacity(0.08),
        editor_document_highlight_write_background: orange.opacity(0.12),
        editor_document_highlight_bracket_background: green.opacity(0.15),
        editor_diff_hunk_added_background: green.opacity(0.12),
        editor_diff_hunk_added_hollow_background: green.opacity(0.06),
        editor_diff_hunk_added_hollow_border: green.opacity(0.4),
        editor_diff_hunk_deleted_background: red.opacity(0.12),
        editor_diff_hunk_deleted_hollow_background: red.opacity(0.06),
        editor_diff_hunk_deleted_hollow_border: red.opacity(0.4),
        terminal_background: editor_bg,
        terminal_foreground: text,
        terminal_bright_foreground: text,
        terminal_dim_foreground: text_muted,
        terminal_ansi_background: editor_bg,
        terminal_ansi_black: hsla(0.0, 0.0, 0.15, 1.0),
        terminal_ansi_bright_black: hsla(0.0, 0.0, 0.35, 1.0),
        terminal_ansi_dim_black: hsla(0.0, 0.0, 0.45, 1.0),
        terminal_ansi_red: red,
        terminal_ansi_bright_red: hsla(3.0 / 360.0, 0.8, 0.7, 1.0),
        terminal_ansi_dim_red: red.opacity(0.7),
        terminal_ansi_green: green,
        terminal_ansi_bright_green: hsla(112.0 / 360.0, 0.6, 0.6, 1.0),
        terminal_ansi_dim_green: green.opacity(0.7),
        terminal_ansi_yellow: orange,
        terminal_ansi_bright_yellow: hsla(42.0 / 360.0, 0.9, 0.65, 1.0),
        terminal_ansi_dim_yellow: orange.opacity(0.7),
        terminal_ansi_blue: accent,
        terminal_ansi_bright_blue: hsla(207.0 / 360.0, 0.8, 0.65, 1.0),
        terminal_ansi_dim_blue: accent.opacity(0.7),
        terminal_ansi_magenta: hsla(265.0 / 360.0, 0.45, 0.55, 1.0),
        terminal_ansi_bright_magenta: hsla(265.0 / 360.0, 0.6, 0.73, 1.0),
        terminal_ansi_dim_magenta: hsla(265.0 / 360.0, 0.3, 0.65, 1.0),
        terminal_ansi_cyan: hsla(175.0 / 360.0, 0.45, 0.48, 1.0),
        terminal_ansi_bright_cyan: hsla(175.0 / 360.0, 0.6, 0.68, 1.0),
        terminal_ansi_dim_cyan: hsla(175.0 / 360.0, 0.3, 0.58, 1.0),
        terminal_ansi_white: hsla(0.0, 0.0, 0.95, 1.0),
        terminal_ansi_bright_white: hsla(0.0, 0.0, 1.0, 1.0),
        terminal_ansi_dim_white: hsla(0.0, 0.0, 0.85, 1.0),
        link_text_hover: accent,
        version_control_added: green,
        version_control_deleted: red,
        version_control_modified: orange,
        version_control_renamed: accent,
        version_control_conflict: red,
        version_control_ignored: text_muted,
        version_control_word_added: green_bg,
        version_control_word_deleted: red_bg,
        version_control_conflict_marker_ours: accent.opacity(0.3),
        version_control_conflict_marker_theirs: red.opacity(0.3),
        vim_normal_background: transparent,
        vim_insert_background: transparent,
        vim_replace_background: transparent,
        vim_visual_background: transparent,
        vim_visual_line_background: transparent,
        vim_visual_block_background: transparent,
        vim_yank_background: accent.opacity(0.16),
        vim_helix_jump_label_foreground: accent,
        vim_helix_normal_background: transparent,
        vim_helix_select_background: transparent,
        vim_normal_foreground: transparent,
        vim_insert_foreground: transparent,
        vim_replace_foreground: transparent,
        vim_visual_foreground: transparent,
        vim_visual_line_foreground: transparent,
        vim_visual_block_foreground: transparent,
        vim_helix_normal_foreground: transparent,
        vim_helix_select_foreground: transparent,
    };

    let status = StatusColors {
        conflict: orange,
        conflict_background: orange_bg,
        conflict_border: orange_border,
        created: green,
        created_background: green_bg,
        created_border: green_border,
        deleted: red,
        deleted_background: red_bg,
        deleted_border: hsla(3.0 / 360.0, 0.613, 0.82, 1.0),
        error: red,
        error_background: red_bg,
        error_border: hsla(3.0 / 360.0, 0.613, 0.82, 1.0),
        hidden: text_muted,
        hidden_background: element_bg,
        hidden_border: border_variant,
        hint: accent.opacity(0.7),
        hint_background: accent.opacity(0.08),
        hint_border: accent.opacity(0.2),
        ignored: text_muted,
        ignored_background: element_bg,
        ignored_border: border_variant,
        info: accent,
        info_background: accent.opacity(0.08),
        info_border: accent.opacity(0.2),
        modified: orange,
        modified_background: orange_bg,
        modified_border: orange_border,
        predictive: icon_muted,
        predictive_background: green_bg.opacity(0.6),
        predictive_border: green_border.opacity(0.6),
        renamed: accent,
        renamed_background: accent.opacity(0.08),
        renamed_border: accent.opacity(0.2),
        success: green,
        success_background: green_bg,
        success_border: green_border,
        unreachable: text_muted,
        unreachable_background: element_bg,
        unreachable_border: border_variant,
        warning: orange,
        warning_background: orange_bg,
        warning_border: orange_border,
    };

    Theme {
        id: "jetbrains_light".to_string(),
        name: "JetBrains IntelliJ Light".into(),
        appearance: Appearance::Light,
        styles: ThemeStyles {
            window_background_appearance: WindowBackgroundAppearance::Opaque,
            system: SystemColors::default(),
            accents: AccentColors::light(),
            colors,
            status,
            player: PlayerColors::light(),
            syntax: Arc::new(SyntaxTheme::new(vec![
                ("attribute".into(), accent.into()),
                ("boolean".into(), orange.into()),
                ("comment".into(), text_muted.into()),
                ("comment.doc".into(), text_placeholder.into()),
                ("constant".into(), orange.into()),
                ("constructor".into(), accent.into()),
                ("embedded".into(), HighlightStyle::default()),
                (
                    "emphasis".into(),
                    HighlightStyle {
                        font_style: Some(FontStyle::Italic),
                        ..HighlightStyle::default()
                    },
                ),
                (
                    "emphasis.strong".into(),
                    HighlightStyle {
                        font_weight: Some(FontWeight::BOLD),
                        ..HighlightStyle::default()
                    },
                ),
                ("enum".into(), accent.into()),
                ("function".into(), accent.into()),
                ("function.method".into(), accent.into()),
                ("function.definition".into(), accent.into()),
                ("hint".into(), icon_muted.into()),
                (
                    "keyword".into(),
                    hsla(220.0 / 360.0, 0.85, 0.40, 1.0).into(),
                ),
                ("label".into(), HighlightStyle::default()),
                ("link_text".into(), accent.into()),
                (
                    "link_uri".into(),
                    HighlightStyle {
                        color: Some(green),
                        font_style: Some(FontStyle::Italic),
                        ..HighlightStyle::default()
                    },
                ),
                ("namespace".into(), text.into()),
                ("number".into(), accent.into()),
                ("operator".into(), HighlightStyle::default()),
                ("predictive".into(), icon_muted.into()),
                (
                    "preproc".into(),
                    hsla(220.0 / 360.0, 0.85, 0.40, 1.0).into(),
                ),
                ("primary".into(), HighlightStyle::default()),
                ("property".into(), accent.into()),
                ("punctuation".into(), text_muted.into()),
                ("punctuation.bracket".into(), text_muted.into()),
                ("punctuation.delimiter".into(), text_muted.into()),
                ("punctuation.list_marker".into(), text_muted.into()),
                ("punctuation.markup".into(), text_muted.into()),
                ("punctuation.special".into(), accent.into()),
                ("selector".into(), accent.into()),
                ("selector.pseudo".into(), accent.into()),
                ("string".into(), green.into()),
                ("string.escape".into(), orange.into()),
                ("string.regex".into(), red.into()),
                ("string.special".into(), orange.into()),
                ("string.special.symbol".into(), accent.into()),
                ("tag".into(), accent.into()),
                ("text.literal".into(), accent.into()),
                (
                    "title".into(),
                    HighlightStyle {
                        font_weight: Some(FontWeight::BOLD),
                        ..HighlightStyle::default()
                    },
                ),
                ("type".into(), accent.into()),
                ("variant".into(), accent.into()),
                ("variable".into(), text.into()),
                ("variable.special".into(), red.into()),
                ("diff.plus".into(), green.into()),
                ("diff.minus".into(), red.into()),
            ])),
        },
    }
}
