//! The Tokyo Night family: the canonical palettes the Tokyo Night tones fill.
//!
//! Tokyo Night spells its tones by hue, and Night and Storm share one hue
//! column: only the pane base parts them. One constructor therefore takes the
//! base as its parameter, and the two base constants name the modes. Day is
//! the light column, with its own constructor.

use super::{Color, Markdown, Palette};

/// The Night pane base.
pub(super) const TOKYO_NIGHT_BG: Color = Color::rgb(0x1a, 0x1b, 0x26);

/// The Storm pane base: the Night column over a lighter base.
pub(super) const TOKYO_NIGHT_STORM_BG: Color = Color::rgb(0x24, 0x28, 0x3b);

/// The canonical palette the Tokyo Night and Tokyo Night Storm families fill:
/// the fifth palette family.
///
/// The two modes share every hue and the highlight surface, so this constructor
/// binds the column once and takes only the pane base. Several slots share one
/// tone, as the Catppuccin constructor shares its blue: `bg_highlight` fills the
/// surface and its two quieter steps, and the comment tone fills the punctuation
/// and comment channels.
///
/// The tones the column carries but no slot sits on — the numbered blues and
/// greens, the second red and magenta, the gutter and terminal grays — stay
/// unbound, as `nord5` does.
pub(super) fn tokyo_night(bg: Color) -> Palette {
    let fg = Color::rgb(0xc0, 0xca, 0xf5);
    let fg_dark = Color::rgb(0xa9, 0xb1, 0xd6);
    let comment = Color::rgb(0x56, 0x5f, 0x89);
    let bg_highlight = Color::rgb(0x29, 0x2e, 0x42);
    let red = Color::rgb(0xf7, 0x76, 0x8e);
    let orange = Color::rgb(0xff, 0x9e, 0x64);
    let yellow = Color::rgb(0xe0, 0xaf, 0x68);
    let green = Color::rgb(0x9e, 0xce, 0x6a);
    let teal = Color::rgb(0x1a, 0xbc, 0x9c);
    let cyan = Color::rgb(0x7d, 0xcf, 0xff);
    let blue = Color::rgb(0x7a, 0xa2, 0xf7);
    let magenta = Color::rgb(0xbb, 0x9a, 0xf7);
    let purple = Color::rgb(0x9d, 0x7c, 0xd8);
    let success = green;
    let error = red;
    Palette {
        bg,
        fg,
        muted: comment,
        faint: bg_highlight,
        subtle: fg_dark,
        surface: bg_highlight,
        surface_alt: bg_highlight,
        accent: teal,
        info: blue,
        success,
        warning: yellow,
        error,
        user: magenta,
        assistant: magenta,
        tool: purple,
        markdown: Markdown {
            heading: [blue, red, orange, yellow, green, teal, magenta],
            link: magenta,
            link_url: blue,
            quote: magenta,
            list_marker: teal,
            emphasis: red,
            inline_code: green,
            code_keyword: purple,
            code_type: yellow,
            code_function: blue,
            code_variable: fg,
            code_constant: orange,
            code_string: green,
            code_number: orange,
            code_operator: cyan,
            code_punctuation: comment,
            code_comment: comment,
        },
        diff_add: success.tint_over(bg),
        diff_remove: error.tint_over(bg),
        diff_context: None,
    }
}

/// The canonical palette the Tokyo Night Day family fills: the light half of
/// the fifth palette family.
///
/// This constructor binds the day column, whose hues are darker than the night
/// column's so they stay readable on the light base. Several slots share one
/// tone as in the dark modes: `bg_highlight` fills the surface and its two
/// quieter steps, and the comment tone fills the punctuation and comment
/// channels.
pub(super) fn tokyo_night_day() -> Palette {
    let bg = Color::rgb(0xe1, 0xe2, 0xe7);
    let fg = Color::rgb(0x37, 0x60, 0xbf);
    let fg_dark = Color::rgb(0x61, 0x72, 0xb0);
    let comment = Color::rgb(0x84, 0x8c, 0xb5);
    let bg_highlight = Color::rgb(0xc4, 0xc8, 0xda);
    let red = Color::rgb(0xf5, 0x2a, 0x65);
    let orange = Color::rgb(0xb1, 0x5c, 0x00);
    let yellow = Color::rgb(0x8c, 0x6c, 0x3e);
    let green = Color::rgb(0x58, 0x75, 0x39);
    let teal = Color::rgb(0x11, 0x8c, 0x74);
    let cyan = Color::rgb(0x00, 0x71, 0x97);
    let blue = Color::rgb(0x2e, 0x7d, 0xe9);
    let magenta = Color::rgb(0x98, 0x54, 0xf1);
    let purple = Color::rgb(0x78, 0x47, 0xbd);
    let success = green;
    let error = red;
    Palette {
        bg,
        fg,
        muted: comment,
        faint: bg_highlight,
        subtle: fg_dark,
        surface: bg_highlight,
        surface_alt: bg_highlight,
        accent: teal,
        info: blue,
        success,
        warning: yellow,
        error,
        user: magenta,
        assistant: magenta,
        tool: purple,
        markdown: Markdown {
            heading: [blue, red, orange, yellow, green, teal, magenta],
            link: magenta,
            link_url: blue,
            quote: magenta,
            list_marker: teal,
            emphasis: red,
            inline_code: green,
            code_keyword: purple,
            code_type: yellow,
            code_function: blue,
            code_variable: fg,
            code_constant: orange,
            code_string: green,
            code_number: orange,
            code_operator: cyan,
            code_punctuation: comment,
            code_comment: comment,
        },
        diff_add: success.tint_over(bg),
        diff_remove: error.tint_over(bg),
        diff_context: None,
    }
}
