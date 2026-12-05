//! The One family: the canonical palettes the One Dark and One Light tones
//! fill.
//!
//! One spells its hue column per mode, as Gruvbox does: a dark column over the
//! dark neutrals, a light column over the light ones. Neither column carries a
//! subtext step, so each constructor folds its quiet steps onto the tones it has.
//!
//! The diff surfaces derive as every family's do: the success and error tones
//! tinted under `tint_over` the base. The One Dark base sits below that blend's
//! luma midpoint, so its tints scale the hue down; the One Light base sits above
//! it, so its tints blend toward white. Either way the syntax foreground stays
//! readable on top.

use super::{Color, Markdown, Palette};

/// The canonical palette the One Dark family fills: the seventh palette family.
///
/// Ten named tones and the selection shade fill every slot. Several slots share
/// one tone, as the Catppuccin constructor shares its blue: the selection shade
/// fills the surface and its two quieter steps, and the comment tone fills the
/// muted and subtle steps beside the punctuation and comment channels — the dark
/// column carries no subtext pair, so the gray ladder is flat.
///
/// One's violet carries both lanes, the tool marker, and the link, quote, keyword
/// and last two heading slots. The blue likewise carries the accent, the
/// informational slot, the function channel and the generic heading.
///
/// The orange tone comes verbatim from the published set, which names it `hue-6`;
/// it fills the constant and number channels and the third heading.
///
/// Two set tones stay unbound, as `nord5` does: `mono-2`, the second gray, sits
/// between the comment and default text steps, and `hue-5-2`, the second red,
/// sits at no slot.
pub(super) fn one_dark() -> Palette {
    let bg = Color::rgb(0x28, 0x2c, 0x34);
    let fg = Color::rgb(0xab, 0xb2, 0xbf);
    let selection = Color::rgb(0x3e, 0x44, 0x51);
    let comment = Color::rgb(0x5c, 0x63, 0x70);
    let red = Color::rgb(0xe0, 0x6c, 0x75);
    let orange = Color::rgb(0xd1, 0x9a, 0x66);
    let yellow = Color::rgb(0xe5, 0xc0, 0x7b);
    let green = Color::rgb(0x98, 0xc3, 0x79);
    let blue = Color::rgb(0x61, 0xaf, 0xef);
    let violet = Color::rgb(0xc6, 0x78, 0xdd);
    let cyan = Color::rgb(0x56, 0xb6, 0xc2);
    let success = green;
    let error = red;
    Palette {
        bg,
        fg,
        muted: comment,
        faint: selection,
        subtle: comment,
        surface: selection,
        surface_alt: selection,
        accent: blue,
        info: blue,
        success,
        warning: yellow,
        error,
        user: violet,
        assistant: violet,
        tool: violet,
        markdown: Markdown {
            heading: [blue, red, orange, yellow, green, violet, violet],
            link: violet,
            link_url: blue,
            quote: violet,
            list_marker: cyan,
            emphasis: red,
            inline_code: green,
            code_keyword: violet,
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

/// The canonical palette the One Light family fills: the light half of the
/// seventh palette family.
///
/// This constructor binds the light column, whose hues are darker than the dark
/// column's so they stay readable on the light base. The column carries one gray
/// and no subtext pair, so that gray fills the faint, muted and subtle steps and
/// the punctuation and comment channels alike.
///
/// The surfaces take the selection shade the set derives from its base (darkened
/// eight percent), mirroring the dark family's lightened step.
///
/// The orange tone comes verbatim from the published set, which names it `hue-6`.
/// Two set tones stay unbound, as `nord5` does: `mono-2`, the second gray, and
/// `hue-5-2`, the second red.
pub(super) fn one_light() -> Palette {
    let bg = Color::rgb(0xfa, 0xfa, 0xfa);
    let fg = Color::rgb(0x38, 0x3a, 0x42);
    let selection = Color::rgb(0xe5, 0xe5, 0xe6);
    let gray = Color::rgb(0xa0, 0xa1, 0xa7);
    let red = Color::rgb(0xe4, 0x56, 0x49);
    let orange = Color::rgb(0x98, 0x68, 0x01);
    let yellow = Color::rgb(0xc1, 0x84, 0x01);
    let green = Color::rgb(0x50, 0xa1, 0x4f);
    let blue = Color::rgb(0x40, 0x78, 0xf2);
    let violet = Color::rgb(0xa6, 0x26, 0xa4);
    let cyan = Color::rgb(0x01, 0x84, 0xbc);
    let success = green;
    let error = red;
    Palette {
        bg,
        fg,
        muted: gray,
        faint: gray,
        subtle: gray,
        surface: selection,
        surface_alt: selection,
        accent: blue,
        info: blue,
        success,
        warning: yellow,
        error,
        user: violet,
        assistant: violet,
        tool: violet,
        markdown: Markdown {
            heading: [blue, red, orange, yellow, green, violet, violet],
            link: violet,
            link_url: blue,
            quote: violet,
            list_marker: cyan,
            emphasis: red,
            inline_code: green,
            code_keyword: violet,
            code_type: yellow,
            code_function: blue,
            code_variable: fg,
            code_constant: orange,
            code_string: green,
            code_number: orange,
            code_operator: cyan,
            code_punctuation: gray,
            code_comment: gray,
        },
        diff_add: success.tint_over(bg),
        diff_remove: error.tint_over(bg),
        diff_context: None,
    }
}
