//! `style_text`: the `StyleHint` table, pinned byte for byte against the
//! canonical palette.
//!
//! Every styled arm emits one CSI sequence — the named attributes in order,
//! then the foreground run `38;2;R;G;B`, then the row's background run
//! `48;2;R;G;B`, closed by `\x1b[0m`. The RGB triples below are written out as
//! literals on purpose: a test that read the slot it asserts would pin nothing.

use agnt_render::transcript::ir::StyleHint;

use super::ansi_support::{MOCHA_BASE, all_hints, mocha, style_text};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// ---------------------------------------------------------------------------
// Status and diff hints
// ---------------------------------------------------------------------------

/// WHEN `DiffAdd` or `Success` is styled, THE `style_text` function SHALL paint
/// the theme's success slot.
#[test]
fn test_ansi_style_text_success_paints_the_success_slot() {
    // Catppuccin Mocha green.
    assert_eq!(
        style_text("ok", &StyleHint::Success, &mocha(), true),
        format!("\x1b[38;2;166;227;161;{MOCHA_BASE}mok\x1b[0m")
    );
    assert_eq!(
        style_text("+add", &StyleHint::DiffAdd, &mocha(), true),
        format!("\x1b[38;2;166;227;161;{MOCHA_BASE}m+add\x1b[0m")
    );
}

/// WHEN `DiffRemove` or `Error` is styled, THE `style_text` function SHALL paint
/// the theme's error slot.
#[test]
fn test_ansi_style_text_error_paints_the_error_slot() {
    // Catppuccin Mocha red.
    assert_eq!(
        style_text("bad", &StyleHint::Error, &mocha(), true),
        format!("\x1b[38;2;243;139;168;{MOCHA_BASE}mbad\x1b[0m")
    );
    assert_eq!(
        style_text("-del", &StyleHint::DiffRemove, &mocha(), true),
        format!("\x1b[38;2;243;139;168;{MOCHA_BASE}m-del\x1b[0m")
    );
}

/// WHEN `DiffHunk` is styled, THE `style_text` function SHALL emit bold in the
/// theme's notice slot: the hunk header wears the same ink the pane paints it.
#[test]
fn test_ansi_style_text_diff_hunk_is_bold_in_the_notice_slot() {
    // Catppuccin Mocha subtext0.
    assert_eq!(
        style_text("@@", &StyleHint::DiffHunk, &mocha(), true),
        format!("\x1b[1;38;2;166;173;200;{MOCHA_BASE}m@@\x1b[0m")
    );
}

// ---------------------------------------------------------------------------
// Markdown element hints
// ---------------------------------------------------------------------------

/// WHEN an emphasis hint is styled, THE `style_text` function SHALL keep the
/// arm's attributes in order and paint the emphasis slot.
#[test]
fn test_ansi_style_text_emphasis_carries_weight_in_the_emphasis_slot() {
    // Catppuccin Mocha red.
    assert_eq!(
        style_text("b", &StyleHint::MdBold, &mocha(), true),
        format!("\x1b[1;38;2;243;139;168;{MOCHA_BASE}mb\x1b[0m")
    );
    assert_eq!(
        style_text("i", &StyleHint::MdItalic, &mocha(), true),
        format!("\x1b[3;38;2;243;139;168;{MOCHA_BASE}mi\x1b[0m")
    );
    assert_eq!(
        style_text("bi", &StyleHint::MdBoldItalic, &mocha(), true),
        format!("\x1b[1;3;38;2;243;139;168;{MOCHA_BASE}mbi\x1b[0m")
    );
}

/// WHEN `Meta` or `Muted` is styled, THE `style_text` function SHALL paint the
/// theme's muted slot with no modifier: the pane dims neither, so neither does the
/// drawer.
#[test]
fn test_ansi_style_text_meta_and_muted_carry_the_muted_slot_alone() {
    // Catppuccin Mocha overlay1.
    assert_eq!(
        style_text("meta", &StyleHint::Meta, &mocha(), true),
        format!("\x1b[38;2;127;132;156;{MOCHA_BASE}mmeta\x1b[0m")
    );
    assert_eq!(
        style_text("dim", &StyleHint::Muted, &mocha(), true),
        format!("\x1b[38;2;127;132;156;{MOCHA_BASE}mdim\x1b[0m")
    );
}

/// WHEN `MdInlineCode` is styled, THE `style_text` function SHALL paint the
/// inline-code slot with no attributes.
#[test]
fn test_ansi_style_text_inline_code_paints_its_slot() {
    // Catppuccin Mocha green.
    assert_eq!(
        style_text("c", &StyleHint::MdInlineCode, &mocha(), true),
        format!("\x1b[38;2;166;227;161;{MOCHA_BASE}mc\x1b[0m")
    );
}

/// WHEN a syntax hint is styled, THE `style_text` function SHALL paint the
/// same-named markdown slot with no attributes.
#[test]
fn test_ansi_style_text_code_hints_paint_their_own_slots() -> Result<()> {
    let cases = [
        // Catppuccin Mocha mauve.
        (StyleHint::MdCodeKeyword, "38;2;203;166;247"),
        // yellow.
        (StyleHint::MdCodeType, "38;2;249;226;175"),
        // blue.
        (StyleHint::MdCodeFunction, "38;2;137;180;250"),
        // text.
        (StyleHint::MdCodeVariable, "38;2;205;214;244"),
        // peach.
        (StyleHint::MdCodeConstant, "38;2;250;179;135"),
        // green.
        (StyleHint::MdCodeString, "38;2;166;227;161"),
        // peach.
        (StyleHint::MdCodeNumber, "38;2;250;179;135"),
        // sky.
        (StyleHint::MdCodeOperator, "38;2;137;220;235"),
        // overlay2.
        (StyleHint::MdCodePunctuation, "38;2;147;153;178"),
    ];

    for (hint, expected) in cases {
        assert_eq!(
            style_text("t", &hint, &mocha(), true),
            format!("\x1b[{expected};{MOCHA_BASE}mt\x1b[0m"),
            "{hint:?} must paint its own slot"
        );
    }
    Ok(())
}

/// WHEN `MdCodeComment` is styled, THE `style_text` function SHALL italicise it
/// in the code-comment slot.
#[test]
fn test_ansi_style_text_code_comment_is_italic_in_its_slot() {
    // Catppuccin Mocha overlay2.
    assert_eq!(
        style_text("// c", &StyleHint::MdCodeComment, &mocha(), true),
        format!("\x1b[3;38;2;147;153;178;{MOCHA_BASE}m// c\x1b[0m")
    );
}

/// WHEN `MdHeading(n)` is styled for a level in 1..=6, THE `style_text`
/// function SHALL bold it in that level's heading slot.
#[test]
fn test_ansi_style_text_headings_paint_their_level_slot() -> Result<()> {
    // Catppuccin Mocha heading slots 1..=6: red, peach, yellow, green,
    // sapphire, lavender.
    let cases = [
        (1u8, "38;2;243;139;168"),
        (2, "38;2;250;179;135"),
        (3, "38;2;249;226;175"),
        (4, "38;2;166;227;161"),
        (5, "38;2;116;199;236"),
        (6, "38;2;180;190;254"),
    ];

    for (level, expected) in cases {
        assert_eq!(
            style_text("h", &StyleHint::MdHeading(level), &mocha(), true),
            format!("\x1b[1;{expected};{MOCHA_BASE}mh\x1b[0m"),
            "heading level {level} must paint its own slot"
        );
    }
    Ok(())
}

/// WHEN `MdHeading` names level 0 or a level above 6, THE `style_text` function
/// SHALL fall back to the generic heading slot, index 0.
#[test]
fn test_ansi_style_text_heading_fallback_uses_the_generic_slot() {
    // Catppuccin Mocha heading slot 0: blue.
    for level in [0u8, 7, 250] {
        assert_eq!(
            style_text("h", &StyleHint::MdHeading(level), &mocha(), true),
            format!("\x1b[1;38;2;137;180;250;{MOCHA_BASE}mh\x1b[0m"),
            "level {level} must fall back to the generic heading slot"
        );
    }
}

/// WHEN a link, link-url, quote, or list marker is styled, THE `style_text`
/// function SHALL paint that element's slot.
#[test]
fn test_ansi_style_text_link_quote_and_list_marker_paint_their_slots() {
    // Catppuccin Mocha lavender, blue, pink, and teal.
    assert_eq!(
        style_text("link", &StyleHint::MdLink, &mocha(), true),
        format!("\x1b[38;2;180;190;254;{MOCHA_BASE}mlink\x1b[0m")
    );
    assert_eq!(
        style_text("url", &StyleHint::MdLinkUrl, &mocha(), true),
        format!("\x1b[3;4;38;2;137;180;250;{MOCHA_BASE}murl\x1b[0m")
    );
    assert_eq!(
        style_text("quote", &StyleHint::MdQuote, &mocha(), true),
        format!("\x1b[38;2;245;194;231;{MOCHA_BASE}mquote\x1b[0m")
    );
    assert_eq!(
        style_text("- ", &StyleHint::MdListMarker, &mocha(), true),
        format!("\x1b[38;2;148;226;213;{MOCHA_BASE}m- \x1b[0m")
    );
}

// ---------------------------------------------------------------------------
// The row background
// ---------------------------------------------------------------------------

/// WHEN a hint names no slot of its own, THE `style_text` function SHALL paint it
/// in the pane's body ink over the pane's base: the ink a row with no lane sits
/// in.
#[test]
fn test_ansi_style_text_unstyled_hints_carry_the_body_ink() {
    // Catppuccin Mocha text.
    let body = "38;2;205;214;244";
    let hints = [
        StyleHint::Normal,
        StyleHint::Emphasis,
        StyleHint::Cancelled,
        StyleHint::MdCodePlain,
    ];

    for hint in hints {
        assert_eq!(
            style_text("x", &hint, &mocha(), true),
            format!("\x1b[{body};{MOCHA_BASE}mx\x1b[0m"),
            "{hint:?}"
        );
    }
}

/// WHEN `use_color` is false, THE `style_text` function SHALL CONTINUE TO return
/// the text unchanged for every hint: no escape, no background.
#[test]
fn test_ansi_style_text_no_color_returns_the_plain_text() -> Result<()> {
    for hint in all_hints() {
        assert_eq!(
            style_text("plain", &hint, &mocha(), false),
            "plain",
            "{hint:?} must stay plain without color"
        );
    }
    Ok(())
}

/// WHEN a span has no cell to paint, THE `style_text` function SHALL emit no
/// escape: a blank row has no surface to show.
#[test]
fn test_ansi_style_text_blank_text_paints_nothing() -> Result<()> {
    for hint in all_hints() {
        assert_eq!(
            style_text("", &hint, &mocha(), true),
            "",
            "{hint:?} must paint no escape around no cell"
        );
    }
    Ok(())
}
