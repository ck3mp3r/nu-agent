//! The canonical palette the Nord family fills: the second palette family.
//!
//! Nord names its tones by number, not by role, so each slot takes the numbered
//! tone that carries the role; several slots share one tone, as the Catppuccin
//! constructor shares its blue. The tones stay at full strength: nord0 and
//! nord1 already part by enough lightness for the user-turn surface, so no
//! painted shade replaces the official one.
//!
//! One tone carries no slot: `nord5` is the mid Snow Storm tone, and no slot
//! sits at that lightness.

use super::{Color, Markdown, Palette};

pub(super) fn nord() -> Palette {
    let nord0 = Color::rgb(0x2e, 0x34, 0x40);
    let nord1 = Color::rgb(0x3b, 0x42, 0x52);
    let nord2 = Color::rgb(0x43, 0x4c, 0x5e);
    let nord3 = Color::rgb(0x4c, 0x56, 0x6a);
    let nord4 = Color::rgb(0xd8, 0xde, 0xe9);
    let nord6 = Color::rgb(0xec, 0xef, 0xf4);
    let nord7 = Color::rgb(0x8f, 0xbc, 0xbb);
    let nord8 = Color::rgb(0x88, 0xc0, 0xd0);
    let nord9 = Color::rgb(0x81, 0xa1, 0xc1);
    let nord10 = Color::rgb(0x5e, 0x81, 0xac);
    let nord11 = Color::rgb(0xbf, 0x61, 0x6a);
    let nord12 = Color::rgb(0xd0, 0x87, 0x70);
    let nord13 = Color::rgb(0xeb, 0xcb, 0x8b);
    let nord14 = Color::rgb(0xa3, 0xbe, 0x8c);
    let nord15 = Color::rgb(0xb4, 0x8e, 0xad);
    let bg = nord0;
    let success = nord14;
    let error = nord11;
    Palette {
        bg,
        fg: nord6,
        muted: nord3,
        faint: nord2,
        subtle: nord4,
        surface: nord1,
        surface_alt: nord2,
        accent: nord8,
        info: nord9,
        success,
        warning: nord13,
        error,
        user: nord15,
        assistant: nord15,
        tool: nord10,
        markdown: Markdown {
            heading: [nord9, nord11, nord12, nord13, nord14, nord8, nord15],
            link: nord15,
            link_url: nord9,
            quote: nord15,
            list_marker: nord7,
            emphasis: nord11,
            inline_code: nord14,
            code_keyword: nord15,
            code_type: nord13,
            code_function: nord9,
            code_variable: nord6,
            code_constant: nord12,
            code_string: nord14,
            code_number: nord12,
            code_operator: nord8,
            code_punctuation: nord3,
            code_comment: nord3,
        },
        diff_add: success.tint_over(bg),
        diff_remove: error.tint_over(bg),
        diff_context: None,
    }
}
