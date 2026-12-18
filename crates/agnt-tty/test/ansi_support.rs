//! Fixtures for the `TtyView` styler suite: the theme oracles and the hint,
//! row, and escape readers the style-slot and surface groups share.

use agnt_render::transcript::ir::{ContentLine, RowSurface, StyleHint};
use agnt_render::{Color, Theme, ThemeName};

use super::TtyView;

/// The background run Catppuccin Mocha's pane base names.
pub(crate) const MOCHA_BASE: &str = "48;2;30;30;46";
/// The background run Catppuccin Latte's pane base names.
pub(crate) const LATTE_BASE: &str = "48;2;239;241;245";

/// The table's subject: `text` painted in `hint`'s style on the pane's own
/// background — the arm's default, because the caller names no surface.
pub(crate) fn style_text(text: &str, hint: &StyleHint, theme: &Theme, use_color: bool) -> String {
    hint.style(text, theme, use_color, None)
}

/// One row on `surface`, painted in `hint`'s style.
pub(crate) fn on_surface(text: &str, hint: StyleHint, surface: RowSurface) -> ContentLine {
    let mut line = ContentLine::single(text.to_string(), hint);
    line.surface = Some(surface);
    line
}

/// The resolved default theme the CLI hands the stderr renderer.
pub(crate) fn mocha() -> Theme {
    Theme::from(&ThemeName::CatppuccinMocha.resolve())
}

/// The light family, so a slot is proven to track its theme and not a constant.
pub(crate) fn latte() -> Theme {
    Theme::from(&ThemeName::CatppuccinLatte.resolve())
}

/// A theme whose surfaces each carry their own value, so a row's paint names the
/// slot it took rather than a shade two slots happen to share.
pub(crate) fn slots_theme() -> Theme {
    Theme {
        base: rgb(1, 1, 1),
        user_surface: rgb(10, 10, 10),
        code_surface: rgb(20, 20, 20),
        diff_add_bg: rgb(30, 30, 30),
        diff_remove_bg: rgb(31, 31, 31),
        user_accent: rgb(11, 11, 11),
        ..Theme::default()
    }
}

pub(crate) fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { r, g, b }
}

/// Every hint the table maps.
pub(crate) fn all_hints() -> Vec<StyleHint> {
    let mut hints = vec![
        StyleHint::Normal,
        StyleHint::Emphasis,
        StyleHint::Meta,
        StyleHint::Muted,
        StyleHint::Success,
        StyleHint::Error,
        StyleHint::DiffAdd,
        StyleHint::DiffRemove,
        StyleHint::DiffHunk,
        StyleHint::Cancelled,
        StyleHint::MarkerMuted,
        StyleHint::MdBold,
        StyleHint::MdItalic,
        StyleHint::MdBoldItalic,
        StyleHint::MdInlineCode,
        StyleHint::MdCodeKeyword,
        StyleHint::MdCodeType,
        StyleHint::MdCodeFunction,
        StyleHint::MdCodeVariable,
        StyleHint::MdCodeConstant,
        StyleHint::MdCodeString,
        StyleHint::MdCodeNumber,
        StyleHint::MdCodeOperator,
        StyleHint::MdCodePunctuation,
        StyleHint::MdCodeComment,
        StyleHint::MdCodePlain,
        StyleHint::MdLink,
        StyleHint::MdLinkUrl,
        StyleHint::MdQuote,
        StyleHint::MdListMarker,
    ];
    hints.extend((0u8..=7).map(StyleHint::MdHeading));
    hints
}

/// The parameter list of every SGR sequence in `text`.
pub(crate) fn sgr_sequences(text: &str) -> Vec<Vec<u32>> {
    let mut sequences = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("\x1b[") {
        let after = &rest[start + 2..];
        let Some(end) = after.find('m') else {
            break;
        };
        sequences.push(
            after[..end]
                .split(';')
                .filter_map(|raw| raw.parse::<u32>().ok())
                .collect(),
        );
        rest = &after[end..];
    }
    sequences
}

/// The background run an SGR parameter list selects, as `48;2;R;G;B`. The
/// `38;2;R;G;B` foreground run is stepped over whole, so a channel value is
/// never read as a code. A list that selects no extended background answers
/// `None`.
pub(crate) fn background_of(params: &[u32]) -> Option<String> {
    let mut index = 0;
    while let Some(&code) = params.get(index) {
        match code {
            38 => index += 5,
            48 => {
                let channels = params.get(index + 2..index + 5)?;
                return Some(format!(
                    "48;2;{};{};{}",
                    channels[0], channels[1], channels[2]
                ));
            }
            _ => index += 1,
        }
    }
    None
}
