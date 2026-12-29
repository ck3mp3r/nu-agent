use agnt_render::transcript::ir::DiffTint;
use agnt_render::{Palette, ThemeName};
use ratatui::style::{Color, Modifier, Style};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TuiTheme {
    pub focus: Style,
    pub subtle_meta: Style,
    /// Foreground-only bold style behind picker section titles (provider
    /// headers in the model picker, day headers in the session picker). It paints
    /// no background: section titles carry their weight through the bold
    /// modifier alone.
    pub picker_section_header: Style,
    /// Dimmed style for model picker rows whose context window cannot hold the
    /// session's consumed tokens.
    pub picker_row_unavailable: Style,
    pub input_prompt: Style,
    pub input_text: Style,
    pub selection_bg: Style,
    pub role_user: Style,
    pub role_assistant: Style,
    pub role_system: Style,
    /// The in-transcript notice line: a notice row's content and its marker.
    /// Calm and distinct from the system yellow, which the banner keeps.
    pub role_notice: Style,
    pub role_compaction: Style,
    pub lane_prefix_compaction: Style,
    pub row_compaction: Style,
    pub role_tool: Style,
    pub role_separator: Style,
    pub lane_prefix_user: Style,
    pub lane_prefix_assistant: Style,
    pub lane_prefix_tool: Style,
    pub lane_prefix_system: Style,
    pub row_user: Style,
    pub row_user_bg: Color,
    pub row_assistant: Style,
    pub row_tool: Style,
    pub row_system: Style,
    pub tool_meta: Style,
    pub status_queued: Style,
    pub status_running: Style,
    pub status_done: Style,
    pub status_failed: Style,
    pub status_cancelled: Style,
    pub inline_code: Style,
    pub syntax_keyword: Style,
    pub syntax_type: Style,
    pub syntax_function: Style,
    pub syntax_variable: Style,
    pub syntax_constant: Style,
    pub syntax_string: Style,
    pub syntax_number: Style,
    pub syntax_operator: Style,
    pub syntax_punctuation: Style,
    pub syntax_comment: Style,
    pub surface0: Color,
    pub base: Color,
    /// Line-level diff backgrounds. `Add`/`Remove` are dimmed tints of the
    /// status green/red; `Context` is optional and defaults to no background.
    pub diff_add_bg: Color,
    pub diff_remove_bg: Color,
    pub diff_context_bg: Option<Color>,
    /// Markdown element styles. `md_heading[0]` is the generic heading style
    /// (table header cells); `md_heading[1..=6]` are the per-level heading
    /// styles.
    pub md_heading: [Style; 7],
    pub md_link: Style,
    pub md_link_url: Style,
    pub md_quote: Style,
    pub md_list_marker: Style,
    /// Foreground for markdown emphasis (`MdBold`/`MdItalic`/`MdBoldItalic`);
    /// the arms add the BOLD/ITALIC modifiers on top.
    pub md_emphasis: Style,
    /// The canonical palette these styles derive from. The render widgets read
    /// their neutral surfaces from it, never from a terminal style.
    pub palette: Palette,
}

fn fg(color: Color) -> Style {
    Style::default().fg(color)
}

fn fg_dim(color: Color) -> Style {
    fg(color).add_modifier(Modifier::DIM)
}

/// A canonical palette color as the terminal color that paints it.
fn tui_color(color: agnt_render::Color) -> Color {
    Color::Rgb(color.r, color.g, color.b)
}

impl TuiTheme {
    pub fn catppuccin_mocha() -> Self {
        Self::from_palette(&ThemeName::CatppuccinMocha.resolve())
    }

    pub fn catppuccin_latte() -> Self {
        Self::from_palette(&ThemeName::CatppuccinLatte.resolve())
    }

    pub fn catppuccin_frappe() -> Self {
        Self::from_palette(&ThemeName::CatppuccinFrappe.resolve())
    }

    pub fn catppuccin_macchiato() -> Self {
        Self::from_palette(&ThemeName::CatppuccinMacchiato.resolve())
    }

    /// Derive the terminal vocabulary from the canonical palette: one style per
    /// surface, the weight and emphasis carried as modifiers on top.
    ///
    /// The two chrome-frame styles are the shared theme's own slots — `focus` for the
    /// box around the block that takes the keys, `subtle_meta` for every other frame —
    /// so this surface translates the one slot the drawer's frame role resolves instead
    /// of deciding a shared chrome role's colour for itself.
    pub fn from_palette(palette: &Palette) -> Self {
        let markdown: agnt_render::Markdown = palette.markdown;
        let shared = agnt_render::Theme::from(palette);
        Self {
            focus: fg(tui_color(shared.focus)),
            subtle_meta: fg(tui_color(shared.subtle_meta)),
            picker_section_header: fg(tui_color(palette.subtle)).add_modifier(Modifier::BOLD),
            picker_row_unavailable: fg_dim(tui_color(palette.muted)),
            input_prompt: fg(tui_color(palette.info)),
            input_text: fg(tui_color(palette.fg)),
            selection_bg: Style::default().bg(tui_color(palette.surface_alt)),
            role_user: fg(tui_color(palette.user)),
            role_assistant: fg(tui_color(palette.assistant)),
            role_system: fg(tui_color(palette.warning)),
            role_notice: fg(tui_color(palette.subtle)),
            role_compaction: fg(tui_color(palette.muted)),
            lane_prefix_compaction: fg_dim(tui_color(palette.muted)),
            row_compaction: Style::default(),
            role_tool: fg(tui_color(palette.tool)),
            role_separator: fg(tui_color(palette.faint)),
            lane_prefix_user: fg_dim(tui_color(palette.info)),
            lane_prefix_assistant: fg_dim(tui_color(palette.assistant)),
            lane_prefix_tool: fg_dim(tui_color(palette.tool)),
            lane_prefix_system: fg_dim(tui_color(palette.warning)),
            row_user: fg(tui_color(palette.fg)),
            row_user_bg: tui_color(palette.surface),
            row_assistant: fg(tui_color(palette.fg)),
            row_tool: fg(tui_color(palette.fg)),
            row_system: fg(tui_color(palette.fg)),
            tool_meta: fg_dim(tui_color(palette.muted)),
            status_queued: fg(tui_color(palette.faint)),
            status_running: fg(tui_color(palette.accent)),
            status_done: fg(tui_color(palette.success)),
            status_failed: fg(tui_color(palette.error)),
            status_cancelled: fg(tui_color(palette.faint)),
            inline_code: fg(tui_color(markdown.inline_code)),
            syntax_keyword: fg(tui_color(markdown.code_keyword)),
            syntax_type: fg(tui_color(markdown.code_type)),
            syntax_function: fg(tui_color(markdown.code_function)),
            syntax_variable: fg(tui_color(markdown.code_variable)),
            syntax_constant: fg(tui_color(markdown.code_constant)),
            syntax_string: fg(tui_color(markdown.code_string)),
            syntax_number: fg(tui_color(markdown.code_number)),
            syntax_operator: fg(tui_color(markdown.code_operator)),
            syntax_punctuation: fg(tui_color(markdown.code_punctuation)),
            syntax_comment: fg(tui_color(markdown.code_comment)).add_modifier(Modifier::ITALIC),
            surface0: tui_color(palette.surface),
            base: tui_color(palette.bg),
            diff_add_bg: tui_color(palette.diff_add),
            diff_remove_bg: tui_color(palette.diff_remove),
            diff_context_bg: palette.diff_context.map(tui_color),
            md_heading: [
                fg(tui_color(markdown.heading[0])).add_modifier(Modifier::BOLD),
                fg(tui_color(markdown.heading[1])).add_modifier(Modifier::BOLD),
                fg(tui_color(markdown.heading[2])).add_modifier(Modifier::BOLD),
                fg(tui_color(markdown.heading[3])).add_modifier(Modifier::BOLD),
                fg(tui_color(markdown.heading[4])).add_modifier(Modifier::BOLD),
                fg(tui_color(markdown.heading[5])).add_modifier(Modifier::BOLD),
                fg(tui_color(markdown.heading[6])).add_modifier(Modifier::BOLD),
            ],
            md_link: fg(tui_color(markdown.link)),
            md_link_url: fg(tui_color(markdown.link_url))
                .add_modifier(Modifier::ITALIC)
                .add_modifier(Modifier::UNDERLINED),
            md_quote: fg(tui_color(markdown.quote)),
            md_list_marker: fg(tui_color(markdown.list_marker)),
            md_emphasis: fg(tui_color(markdown.emphasis)),
            palette: *palette,
        }
    }
}

impl Default for TuiTheme {
    fn default() -> Self {
        Self::catppuccin_mocha()
    }
}

/// The line-level diff background for a [`DiffTint`], or `None` when the tint
/// carries no background. `Add`/`Remove` always resolve to the theme's dimmed
/// green/red tints; `Context` resolves to `theme.diff_context_bg`, which is
/// `None` by default so context lines keep the surrounding surface.
pub fn diff_tint_to_bg(tint: &DiffTint, theme: &TuiTheme) -> Option<Color> {
    match tint {
        DiffTint::Add => Some(theme.diff_add_bg),
        DiffTint::Remove => Some(theme.diff_remove_bg),
        DiffTint::Context => theme.diff_context_bg,
    }
}

/// The palette as the record the runtime relays to a plugin: one entry per
/// semantic slot, each color as its rgb triple.
///
/// The surface owns this serialization because it owns the resolution, and the
/// runtime stores what it is handed without learning a palette type. A plugin
/// names a slot by the palette's own name and never learns which family filled
/// it.
pub fn palette_value(palette: &Palette) -> Value {
    json!({
        "bg": rgb_value(palette.bg),
        "fg": rgb_value(palette.fg),
        "muted": rgb_value(palette.muted),
        "faint": rgb_value(palette.faint),
        "subtle": rgb_value(palette.subtle),
        "surface": rgb_value(palette.surface),
        "surface_alt": rgb_value(palette.surface_alt),
        "accent": rgb_value(palette.accent),
        "info": rgb_value(palette.info),
        "success": rgb_value(palette.success),
        "warning": rgb_value(palette.warning),
        "error": rgb_value(palette.error),
        "user": rgb_value(palette.user),
        "assistant": rgb_value(palette.assistant),
        "tool": rgb_value(palette.tool),
        "markdown": markdown_value(palette.markdown),
        "diff_add": rgb_value(palette.diff_add),
        "diff_remove": rgb_value(palette.diff_remove),
        "diff_context": match palette.diff_context {
            Some(color) => rgb_value(color),
            None => Value::Null,
        },
    })
}

// region:    --- Backdrop

impl TuiTheme {
    /// The dim backdrop painted over every cell outside a centered popup: the
    /// screen falls back to the theme's base surface and every glyph dims, so
    /// the transcript behind the popup stays visible but reads as inactive.
    pub(crate) fn popup_backdrop(&self) -> Style {
        Style::default().bg(self.base).add_modifier(Modifier::DIM)
    }
}

// endregion: --- Backdrop

// region:    --- Scrollbar

impl TuiTheme {
    /// The scroll panel scrollbar's track: the unfocused chrome ink, so the
    /// rail reads as part of the frame the panel is drawn in.
    pub(crate) fn scrollbar_track(&self) -> Style {
        self.subtle_meta
    }

    /// The scroll panel scrollbar's thumb: the focused chrome ink, so the thumb
    /// stands out from the track it rides.
    pub(crate) fn scrollbar_thumb(&self) -> Style {
        self.focus
    }
}

// endregion: --- Scrollbar

// region:    --- Danger

impl TuiTheme {
    /// The ink a destructive confirmation wears: its border rules and its title,
    /// so a card that discards work reads apart from every other popup.
    pub(crate) fn danger(&self) -> Style {
        self.status_failed
    }
}

// endregion: --- Danger

// region:    --- Support

/// One color as the rgb triple a plugin reads.
fn rgb_value(color: agnt_render::Color) -> Value {
    json!([color.r, color.g, color.b])
}

/// The markdown element colors as their own record: one vocabulary, so a plugin
/// reads a heading color the same way it reads a lane color.
fn markdown_value(markdown: agnt_render::Markdown) -> Value {
    json!({
        "heading": markdown
            .heading
            .iter()
            .map(|color| rgb_value(*color))
            .collect::<Vec<Value>>(),
        "link": rgb_value(markdown.link),
        "link_url": rgb_value(markdown.link_url),
        "quote": rgb_value(markdown.quote),
        "list_marker": rgb_value(markdown.list_marker),
        "emphasis": rgb_value(markdown.emphasis),
        "inline_code": rgb_value(markdown.inline_code),
        "code_keyword": rgb_value(markdown.code_keyword),
        "code_type": rgb_value(markdown.code_type),
        "code_function": rgb_value(markdown.code_function),
        "code_variable": rgb_value(markdown.code_variable),
        "code_constant": rgb_value(markdown.code_constant),
        "code_string": rgb_value(markdown.code_string),
        "code_number": rgb_value(markdown.code_number),
        "code_operator": rgb_value(markdown.code_operator),
        "code_punctuation": rgb_value(markdown.code_punctuation),
        "code_comment": rgb_value(markdown.code_comment),
    })
}

// endregion: --- Support
