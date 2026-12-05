//! The Gruvbox family: the canonical palettes the gruvbox tones fill.
//!
//! Gruvbox names its tones by lightness, not by role, and spells every hue
//! twice: a bright column for the dark themes and a neutral column for the
//! light ones. Each constructor here takes one mode's column.

use super::{Color, Markdown, Palette};

/// The canonical palette the Gruvbox dark family fills: the third palette
/// family.
///
/// This constructor takes the dark theme's bright hue column, over the
/// dark-side neutrals the slots sit on. Several slots share one tone, as the
/// Catppuccin constructor shares its blue.
///
/// Three tones stay unbound: `light0` is the light theme's base and `light2`,
/// `light3` sit at no dark-side lightness. `violet` is mode-invariant, so this
/// constructor spells it out again beside its light sibling, as gruvbox does.
pub(super) fn gruvbox_dark() -> Palette {
    let dark0 = Color::rgb(0x28, 0x28, 0x28);
    let dark1 = Color::rgb(0x3c, 0x38, 0x36);
    let dark2 = Color::rgb(0x50, 0x49, 0x45);
    let dark3 = Color::rgb(0x66, 0x5c, 0x54);
    let dark4 = Color::rgb(0x7c, 0x6f, 0x64);
    let light1 = Color::rgb(0xeb, 0xdb, 0xb2);
    let light4 = Color::rgb(0xa8, 0x99, 0x84);
    let gray = Color::rgb(0x92, 0x83, 0x74);
    let red = Color::rgb(0xfb, 0x49, 0x34);
    let green = Color::rgb(0xb8, 0xbb, 0x26);
    let yellow = Color::rgb(0xfa, 0xbd, 0x2f);
    let blue = Color::rgb(0x83, 0xa5, 0x98);
    let orange = Color::rgb(0xfe, 0x80, 0x19);
    let purple = Color::rgb(0xd3, 0x86, 0x9b);
    let aqua = Color::rgb(0x8e, 0xc0, 0x7c);
    let violet = Color::rgb(0xb1, 0x62, 0x86);
    let bg = dark0;
    let success = green;
    let error = red;
    Palette {
        bg,
        fg: light1,
        muted: dark4,
        faint: dark3,
        subtle: light4,
        surface: dark1,
        surface_alt: dark2,
        accent: aqua,
        info: blue,
        success,
        warning: yellow,
        error,
        user: purple,
        assistant: purple,
        tool: violet,
        markdown: Markdown {
            heading: [blue, red, orange, yellow, green, aqua, purple],
            link: purple,
            link_url: blue,
            quote: purple,
            list_marker: aqua,
            emphasis: red,
            inline_code: green,
            code_keyword: violet,
            code_type: yellow,
            code_function: blue,
            code_variable: light1,
            code_constant: orange,
            code_string: green,
            code_number: orange,
            code_operator: aqua,
            code_punctuation: gray,
            code_comment: gray,
        },
        diff_add: success.tint_over(bg),
        diff_remove: error.tint_over(bg),
        diff_context: None,
    }
}

/// The canonical palette the Gruvbox light family fills: the light half of the
/// third palette family.
///
/// This constructor takes gruvbox's neutral hue column, the one the light
/// themes paint with, over the light-side neutrals the slots sit on. `light0`
/// is the base: the medium default, symmetric with dark's `dark0`, not the
/// opt-in `bg0_s`/`bg0_h` contrasts.
///
/// Three tones stay unbound: `light3`, `light4` and `dark0` sit at no
/// light-side lightness, and `dark4` — the dark theme's muted step — parts too
/// little from `light0` to read.
pub(super) fn gruvbox_light() -> Palette {
    let light0 = Color::rgb(0xfb, 0xf1, 0xc7);
    let light1 = Color::rgb(0xeb, 0xdb, 0xb2);
    let light2 = Color::rgb(0xd5, 0xc4, 0xa1);
    let dark1 = Color::rgb(0x3c, 0x38, 0x36);
    let dark2 = Color::rgb(0x50, 0x49, 0x45);
    let dark3 = Color::rgb(0x66, 0x5c, 0x54);
    let gray = Color::rgb(0x92, 0x83, 0x74);
    let red = Color::rgb(0x9d, 0x00, 0x06);
    let green = Color::rgb(0x79, 0x74, 0x0e);
    let yellow = Color::rgb(0xb5, 0x76, 0x14);
    let blue = Color::rgb(0x07, 0x66, 0x78);
    let orange = Color::rgb(0xaf, 0x3a, 0x03);
    let purple = Color::rgb(0x8f, 0x3f, 0x71);
    let aqua = Color::rgb(0x42, 0x7b, 0x58);
    let violet = Color::rgb(0xb1, 0x62, 0x86);
    let bg = light0;
    let success = green;
    let error = red;
    Palette {
        bg,
        fg: dark1,
        muted: dark3,
        faint: gray,
        subtle: dark2,
        surface: light1,
        surface_alt: light2,
        accent: aqua,
        info: blue,
        success,
        warning: yellow,
        error,
        user: purple,
        assistant: purple,
        tool: violet,
        markdown: Markdown {
            heading: [blue, red, orange, yellow, green, aqua, purple],
            link: purple,
            link_url: blue,
            quote: purple,
            list_marker: aqua,
            emphasis: red,
            inline_code: green,
            code_keyword: violet,
            code_type: yellow,
            code_function: blue,
            code_variable: dark1,
            code_constant: orange,
            code_string: green,
            code_number: orange,
            code_operator: aqua,
            code_punctuation: gray,
            code_comment: gray,
        },
        diff_add: success.tint_over(bg),
        diff_remove: error.tint_over(bg),
        diff_context: None,
    }
}
