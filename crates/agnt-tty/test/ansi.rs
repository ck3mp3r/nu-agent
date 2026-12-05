//! `style_text`: the `StyleHint` table, pinned byte for byte against the
//! canonical palette.
//!
//! Every styled arm emits one CSI sequence — the named attributes in order,
//! then the foreground run `38;2;R;G;B`, closed by `\x1b[0m`. The RGB triples
//! below are written out as literals on purpose: a test that read the slot it
//! asserts would pin nothing.

use agnt_render::transcript::ir::StyleHint;
use agnt_render::{Theme, ThemeName};

use super::style_text;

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
        "\x1b[38;2;166;227;161mok\x1b[0m"
    );
    assert_eq!(
        style_text("+add", &StyleHint::DiffAdd, &mocha(), true),
        "\x1b[38;2;166;227;161m+add\x1b[0m"
    );
}

/// WHEN `DiffRemove` or `Error` is styled, THE `style_text` function SHALL paint
/// the theme's error slot.
#[test]
fn test_ansi_style_text_error_paints_the_error_slot() {
    // Catppuccin Mocha red.
    assert_eq!(
        style_text("bad", &StyleHint::Error, &mocha(), true),
        "\x1b[38;2;243;139;168mbad\x1b[0m"
    );
    assert_eq!(
        style_text("-del", &StyleHint::DiffRemove, &mocha(), true),
        "\x1b[38;2;243;139;168m-del\x1b[0m"
    );
}

/// WHEN `DiffHunk` is styled, THE `style_text` function SHALL CONTINUE TO emit
/// bold with no foreground: no palette slot carries a hunk color.
#[test]
fn test_ansi_style_text_diff_hunk_is_bold_with_no_foreground() {
    assert_eq!(
        style_text("@@", &StyleHint::DiffHunk, &mocha(), true),
        "\x1b[1m@@\x1b[0m"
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
        "\x1b[1;38;2;243;139;168mb\x1b[0m"
    );
    assert_eq!(
        style_text("i", &StyleHint::MdItalic, &mocha(), true),
        "\x1b[3;38;2;243;139;168mi\x1b[0m"
    );
    assert_eq!(
        style_text("bi", &StyleHint::MdBoldItalic, &mocha(), true),
        "\x1b[1;3;38;2;243;139;168mbi\x1b[0m"
    );
}

/// WHEN `Meta` or `Muted` is styled, THE `style_text` function SHALL dim it in
/// the theme's muted slot.
#[test]
fn test_ansi_style_text_meta_and_muted_are_dim_in_the_muted_slot() {
    // Catppuccin Mocha overlay1.
    assert_eq!(
        style_text("meta", &StyleHint::Meta, &mocha(), true),
        "\x1b[2;38;2;127;132;156mmeta\x1b[0m"
    );
    assert_eq!(
        style_text("dim", &StyleHint::Muted, &mocha(), true),
        "\x1b[2;38;2;127;132;156mdim\x1b[0m"
    );
}

/// WHEN `MdInlineCode` is styled, THE `style_text` function SHALL paint the
/// inline-code slot with no attributes.
#[test]
fn test_ansi_style_text_inline_code_paints_its_slot() {
    // Catppuccin Mocha green.
    assert_eq!(
        style_text("c", &StyleHint::MdInlineCode, &mocha(), true),
        "\x1b[38;2;166;227;161mc\x1b[0m"
    );
}

/// WHEN a syntax hint is styled, THE `style_text` function SHALL paint the
/// same-named markdown slot with no attributes.
#[test]
fn test_ansi_style_text_code_hints_paint_their_own_slots() -> Result<()> {
    let cases = [
        // Catppuccin Mocha mauve.
        (StyleHint::MdCodeKeyword, "\x1b[38;2;203;166;247m"),
        // yellow.
        (StyleHint::MdCodeType, "\x1b[38;2;249;226;175m"),
        // blue.
        (StyleHint::MdCodeFunction, "\x1b[38;2;137;180;250m"),
        // text.
        (StyleHint::MdCodeVariable, "\x1b[38;2;205;214;244m"),
        // peach.
        (StyleHint::MdCodeConstant, "\x1b[38;2;250;179;135m"),
        // green.
        (StyleHint::MdCodeString, "\x1b[38;2;166;227;161m"),
        // peach.
        (StyleHint::MdCodeNumber, "\x1b[38;2;250;179;135m"),
        // sky.
        (StyleHint::MdCodeOperator, "\x1b[38;2;137;220;235m"),
        // overlay2.
        (StyleHint::MdCodePunctuation, "\x1b[38;2;147;153;178m"),
    ];

    for (hint, expected) in cases {
        assert_eq!(
            style_text("t", &hint, &mocha(), true),
            format!("{expected}t\x1b[0m"),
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
        "\x1b[3;38;2;147;153;178m// c\x1b[0m"
    );
}

/// WHEN `MdHeading(n)` is styled for a level in 1..=6, THE `style_text`
/// function SHALL bold it in that level's heading slot.
#[test]
fn test_ansi_style_text_headings_paint_their_level_slot() -> Result<()> {
    // Catppuccin Mocha heading slots 1..=6: red, peach, yellow, green,
    // sapphire, lavender.
    let cases = [
        (1u8, "\x1b[1;38;2;243;139;168m"),
        (2, "\x1b[1;38;2;250;179;135m"),
        (3, "\x1b[1;38;2;249;226;175m"),
        (4, "\x1b[1;38;2;166;227;161m"),
        (5, "\x1b[1;38;2;116;199;236m"),
        (6, "\x1b[1;38;2;180;190;254m"),
    ];

    for (level, expected) in cases {
        assert_eq!(
            style_text("h", &StyleHint::MdHeading(level), &mocha(), true),
            format!("{expected}h\x1b[0m"),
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
            "\x1b[1;38;2;137;180;250mh\x1b[0m",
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
        "\x1b[38;2;180;190;254mlink\x1b[0m"
    );
    assert_eq!(
        style_text("url", &StyleHint::MdLinkUrl, &mocha(), true),
        "\x1b[3;4;38;2;137;180;250murl\x1b[0m"
    );
    assert_eq!(
        style_text("quote", &StyleHint::MdQuote, &mocha(), true),
        "\x1b[38;2;245;194;231mquote\x1b[0m"
    );
    assert_eq!(
        style_text("- ", &StyleHint::MdListMarker, &mocha(), true),
        "\x1b[38;2;148;226;213m- \x1b[0m"
    );
}

// ---------------------------------------------------------------------------
// Gates
// ---------------------------------------------------------------------------

/// WHEN the hint names no color, THE `style_text` function SHALL CONTINUE TO
/// return the text unchanged, even with color on.
#[test]
fn test_ansi_style_text_unstyled_hints_stay_plain_with_color_on() {
    let hints = [
        StyleHint::Normal,
        StyleHint::Emphasis,
        StyleHint::Cancelled,
        StyleHint::MdCodePlain,
    ];

    for hint in hints {
        assert_eq!(style_text("x", &hint, &mocha(), true), "x", "{hint:?}");
    }
}

/// WHEN `use_color` is false, THE `style_text` function SHALL CONTINUE TO return
/// the text unchanged for every hint.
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

// ---------------------------------------------------------------------------
// Theme family and attributes
// ---------------------------------------------------------------------------

/// WHEN the theme is Catppuccin Latte, THE `style_text` function SHALL paint
/// Latte's own slots: the same hint, a different family.
#[test]
fn test_ansi_style_text_latte_paints_its_own_slots() {
    // Catppuccin Latte green and red.
    assert_eq!(
        style_text("ok", &StyleHint::Success, &latte(), true),
        "\x1b[38;2;64;160;43mok\x1b[0m"
    );
    assert_eq!(
        style_text("bad", &StyleHint::Error, &latte(), true),
        "\x1b[38;2;210;15;57mbad\x1b[0m"
    );
}

/// WHEN any hint is styled, THE `style_text` function SHALL select a foreground
/// only: no SGR background ever reaches the terminal.
#[test]
fn test_ansi_style_text_styled_output_carries_no_background() -> Result<()> {
    for hint in all_hints() {
        for theme in [mocha(), latte()] {
            let styled = style_text("x", &hint, &theme, true);
            for params in sgr_sequences(&styled) {
                assert!(
                    !selects_background(&params),
                    "{hint:?} must paint no background: {styled:?}"
                );
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Test Support
// ---------------------------------------------------------------------------

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The resolved default theme the CLI hands the stderr renderer.
fn mocha() -> Theme {
    Theme::from(&ThemeName::CatppuccinMocha.resolve())
}

/// The light family, so a slot is proven to track its theme and not a constant.
fn latte() -> Theme {
    Theme::from(&ThemeName::CatppuccinLatte.resolve())
}

/// Every hint the table maps.
fn all_hints() -> Vec<StyleHint> {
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
fn sgr_sequences(text: &str) -> Vec<Vec<u32>> {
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

/// Whether an SGR parameter list selects a background: the `48` extended form
/// or one of the 40-47 and 100-107 cells. The `38;2;R;G;B` foreground run is
/// stepped over whole, so a channel value is never read as a code.
fn selects_background(params: &[u32]) -> bool {
    let mut index = 0;
    while let Some(&code) = params.get(index) {
        match code {
            38 => index += 5,
            48 => return true,
            40..=47 | 100..=107 => return true,
            _ => index += 1,
        }
    }
    false
}
