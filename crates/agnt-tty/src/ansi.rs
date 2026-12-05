use agnt_render::{Color, Theme, transcript::ir::StyleHint};

/// Map a `StyleHint` to the truecolor SGR escape its theme slot names, or
/// return the input unchanged when `use_color` is false (no ANSI output).
pub fn style_text(text: &str, hint: &StyleHint, theme: &Theme, use_color: bool) -> String {
    if !use_color {
        return text.to_string();
    }
    // Foreground and attributes only: the terminal paints the background, so no
    // theme background slot reaches this surface.
    let markdown = &theme.markdown;
    match hint {
        StyleHint::DiffAdd | StyleHint::Success => sgr(text, "", theme.success),
        StyleHint::DiffRemove | StyleHint::Error => sgr(text, "", theme.error),
        // No palette slot carries a hunk color: the marker keeps its bold only.
        StyleHint::DiffHunk => format!("\x1b[1m{text}\x1b[0m"),
        StyleHint::MdBold => sgr(text, "1", markdown.emphasis),
        StyleHint::MdItalic => sgr(text, "3", markdown.emphasis),
        StyleHint::MdBoldItalic => sgr(text, "1;3", markdown.emphasis),
        StyleHint::Meta | StyleHint::Muted => sgr(text, "2", theme.muted),
        StyleHint::MdInlineCode => sgr(text, "", markdown.inline_code),
        StyleHint::MdCodeKeyword => sgr(text, "", markdown.code_keyword),
        StyleHint::MdCodeType => sgr(text, "", markdown.code_type),
        StyleHint::MdCodeFunction => sgr(text, "", markdown.code_function),
        StyleHint::MdCodeVariable => sgr(text, "", markdown.code_variable),
        StyleHint::MdCodeConstant => sgr(text, "", markdown.code_constant),
        StyleHint::MdCodeString => sgr(text, "", markdown.code_string),
        StyleHint::MdCodeNumber => sgr(text, "", markdown.code_number),
        StyleHint::MdCodeOperator => sgr(text, "", markdown.code_operator),
        StyleHint::MdCodePunctuation => sgr(text, "", markdown.code_punctuation),
        StyleHint::MdCodeComment => sgr(text, "3", markdown.code_comment),
        StyleHint::MdHeading(level) => {
            // Index 0 is the generic heading slot; 1..=6 are the levels.
            let index = if (1..=6).contains(level) {
                usize::from(*level)
            } else {
                0
            };
            sgr(text, "1", markdown.heading[index])
        }
        StyleHint::MdLink => sgr(text, "", markdown.link),
        StyleHint::MdLinkUrl => sgr(text, "3;4", markdown.link_url),
        StyleHint::MdQuote => sgr(text, "", markdown.quote),
        StyleHint::MdListMarker => sgr(text, "", markdown.list_marker),
        StyleHint::Normal | StyleHint::Emphasis | StyleHint::Cancelled | StyleHint::MdCodePlain => {
            text.to_string()
        }
    }
}

// region:    --- Support

/// The escape wrapping `text`: the `attrs` codes in order, then the `color`
/// foreground run, closed by a reset.
fn sgr(text: &str, attrs: &str, color: Color) -> String {
    let separator = if attrs.is_empty() { "" } else { ";" };
    format!(
        "\x1b[{attrs}{separator}38;2;{};{};{}m{text}\x1b[0m",
        color.r, color.g, color.b
    )
}

// endregion: --- Support

#[cfg(test)]
#[path = "../test/ansi.rs"]
mod ansi_test;
