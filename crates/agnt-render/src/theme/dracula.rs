//! The Dracula family: the canonical palette the Dracula tones fill.
//!
//! Dracula is one dark palette, not a column per mode: eleven tones, each
//! carrying a role, fill both the surfaces and the syntax channels. The single
//! constructor here spells them once.
//!
//! The diff surfaces derive as every family's do: the success and error tones
//! tinted under `tint_over` the base. The Dracula base sits below that blend's
//! luma midpoint, so its tints scale the hue down and the syntax foreground
//! stays readable on top.

use super::{Color, Markdown, Palette};

/// The canonical palette the Dracula family fills: the sixth palette family.
///
/// Eleven tones fill every slot. Several slots share one tone, as the
/// Catppuccin constructor shares its blue: the selection gray fills the surface
/// and its two quieter steps, and the comment tone fills the punctuation and
/// comment channels.
///
/// Two slots take a tone the palette does not carry for them. The eleven-tone
/// palette has no subtext step, so `subtle` shares `fg`; and Dracula's blue is
/// purple, so the informational slot takes `cyan` rather than a blue.
///
/// Every tone binds: no Dracula tone sits off a slot, unlike the `nord5` case.
pub(super) fn dracula() -> Palette {
    let bg = Color::rgb(0x28, 0x2a, 0x36);
    let fg = Color::rgb(0xf8, 0xf8, 0xf2);
    let selection = Color::rgb(0x44, 0x47, 0x5a);
    let comment = Color::rgb(0x62, 0x72, 0xa4);
    let red = Color::rgb(0xff, 0x55, 0x55);
    let orange = Color::rgb(0xff, 0xb8, 0x6c);
    let yellow = Color::rgb(0xf1, 0xfa, 0x8c);
    let green = Color::rgb(0x50, 0xfa, 0x7b);
    let purple = Color::rgb(0xbd, 0x93, 0xf9);
    let cyan = Color::rgb(0x8b, 0xe9, 0xfd);
    let pink = Color::rgb(0xff, 0x79, 0xc6);
    let success = green;
    let error = red;
    Palette {
        bg,
        fg,
        muted: comment,
        faint: selection,
        subtle: fg,
        surface: selection,
        surface_alt: selection,
        accent: purple,
        info: cyan,
        success,
        warning: yellow,
        error,
        user: pink,
        assistant: pink,
        tool: purple,
        markdown: Markdown {
            heading: [cyan, red, orange, yellow, green, purple, pink],
            link: pink,
            link_url: cyan,
            quote: pink,
            list_marker: cyan,
            emphasis: red,
            inline_code: green,
            code_keyword: purple,
            code_type: yellow,
            code_function: cyan,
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
