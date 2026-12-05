//! The Solarized family: the canonical palettes the solarized tones fill.
//!
//! Solarized is one sixteen-tone palette, not a column per mode: the eight hues
//! keep their value in both modes, and only the gray ladder flips. Each
//! constructor here therefore spells the same hues and binds the grays of its
//! own mode.
//!
//! The diff surfaces derive as every family's do: the success and error tones
//! tinted under `tint_over` the base. The dark base sits below that blend's luma
//! midpoint, so its tints scale the hue down; the light base sits above it, so
//! its tints blend the hue toward white. Either way the syntax foreground stays
//! readable on top.

use super::{Color, Markdown, Palette};

/// The canonical palette the Solarized dark family fills: the fourth palette
/// family.
///
/// This constructor takes the dark mode's end of the gray ladder, base03 up to
/// base0. Several slots share one tone, as the Catppuccin constructor shares its
/// blue.
///
/// Three tones stay unbound: base1, base2 and base3 are the light side's
/// content and background grays, and no dark-side slot sits at their lightness.
/// The eight hues are mode-invariant, so this constructor spells them out again
/// beside its light sibling, as gruvbox does its violet.
pub(super) fn solarized_dark() -> Palette {
    let base03 = Color::rgb(0x00, 0x2b, 0x36);
    let base02 = Color::rgb(0x07, 0x36, 0x42);
    let base01 = Color::rgb(0x58, 0x6e, 0x75);
    let base00 = Color::rgb(0x65, 0x7b, 0x83);
    let base0 = Color::rgb(0x83, 0x94, 0x96);
    let yellow = Color::rgb(0xb5, 0x89, 0x00);
    let orange = Color::rgb(0xcb, 0x4b, 0x16);
    let red = Color::rgb(0xdc, 0x32, 0x2f);
    let magenta = Color::rgb(0xd3, 0x36, 0x82);
    let violet = Color::rgb(0x6c, 0x71, 0xc4);
    let blue = Color::rgb(0x26, 0x8b, 0xd2);
    let cyan = Color::rgb(0x2a, 0xa1, 0x98);
    let green = Color::rgb(0x85, 0x99, 0x00);
    let bg = base03;
    let success = green;
    let error = red;
    Palette {
        bg,
        fg: base0,
        muted: base01,
        faint: base02,
        subtle: base00,
        surface: base02,
        surface_alt: base02,
        accent: cyan,
        info: blue,
        success,
        warning: yellow,
        error,
        user: violet,
        assistant: violet,
        tool: magenta,
        markdown: Markdown {
            heading: [blue, red, orange, yellow, green, cyan, violet],
            link: violet,
            link_url: blue,
            quote: magenta,
            list_marker: cyan,
            emphasis: red,
            inline_code: green,
            code_keyword: magenta,
            code_type: yellow,
            code_function: blue,
            code_variable: base0,
            code_constant: orange,
            code_string: green,
            code_number: orange,
            code_operator: cyan,
            code_punctuation: base01,
            code_comment: base01,
        },
        diff_add: success.tint_over(bg),
        diff_remove: error.tint_over(bg),
        diff_context: None,
    }
}

/// The canonical palette the Solarized light family fills: the light half of
/// the fourth palette family.
///
/// This constructor takes the light mode's end of the gray ladder, base3 down
/// to base00. The ladder is flat: the eight grays step evenly, so no tone sits
/// between `muted` and `fg`. The quiet notice slot therefore shares `fg`'s tone
/// rather than inventing a step the palette does not carry — the one compromise
/// this family makes, stated here so it is not read as an oversight.
///
/// Three tones stay unbound: base03, base02 and base01 are the dark side's
/// background and comment grays, and no light-side slot sits at their
/// lightness.
pub(super) fn solarized_light() -> Palette {
    let base3 = Color::rgb(0xfd, 0xf6, 0xe3);
    let base2 = Color::rgb(0xee, 0xe8, 0xd5);
    let base1 = Color::rgb(0x93, 0xa1, 0xa1);
    let base0 = Color::rgb(0x83, 0x94, 0x96);
    let base00 = Color::rgb(0x65, 0x7b, 0x83);
    let yellow = Color::rgb(0xb5, 0x89, 0x00);
    let orange = Color::rgb(0xcb, 0x4b, 0x16);
    let red = Color::rgb(0xdc, 0x32, 0x2f);
    let magenta = Color::rgb(0xd3, 0x36, 0x82);
    let violet = Color::rgb(0x6c, 0x71, 0xc4);
    let blue = Color::rgb(0x26, 0x8b, 0xd2);
    let cyan = Color::rgb(0x2a, 0xa1, 0x98);
    let green = Color::rgb(0x85, 0x99, 0x00);
    let bg = base3;
    let success = green;
    let error = red;
    Palette {
        bg,
        fg: base00,
        muted: base0,
        faint: base1,
        subtle: base00,
        surface: base2,
        surface_alt: base2,
        accent: cyan,
        info: blue,
        success,
        warning: yellow,
        error,
        user: violet,
        assistant: violet,
        tool: magenta,
        markdown: Markdown {
            heading: [blue, red, orange, yellow, green, cyan, violet],
            link: violet,
            link_url: blue,
            quote: magenta,
            list_marker: cyan,
            emphasis: red,
            inline_code: green,
            code_keyword: magenta,
            code_type: yellow,
            code_function: blue,
            code_variable: base00,
            code_constant: orange,
            code_string: green,
            code_number: orange,
            code_operator: cyan,
            code_punctuation: base0,
            code_comment: base0,
        },
        diff_add: success.tint_over(bg),
        diff_remove: error.tint_over(bg),
        diff_context: None,
    }
}
