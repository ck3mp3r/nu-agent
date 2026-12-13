use agnt_render::transcript::ir::{ContentLine, DiffTint, Span, StyleHint};
use agnt_render::transcript::markdown::rendered_line_to_plain_text;
use agnt_render::{Color, Theme};

/// Map a `StyleHint` to the truecolor SGR escape its theme slot names, or
/// return the input unchanged when `use_color` is false (no ANSI output).
pub fn style_text(text: &str, hint: &StyleHint, theme: &Theme, use_color: bool) -> String {
    style_text_on(text, hint, theme, use_color, None)
}

/// As [`style_text`], painting `background` behind the text.
///
/// A diff row takes its line-level tint here: the background rides in the same
/// escape as each span's own foreground, so the band survives the per-span
/// reset and the span keeps the syntax color the hint names.
pub(crate) fn style_text_on(
    text: &str,
    hint: &StyleHint,
    theme: &Theme,
    use_color: bool,
    background: Option<Color>,
) -> String {
    if !use_color {
        return text.to_string();
    }
    let markdown = &theme.markdown;
    match hint {
        StyleHint::DiffAdd | StyleHint::Success => sgr(text, "", Some(theme.success), background),
        StyleHint::DiffRemove | StyleHint::Error => sgr(text, "", Some(theme.error), background),
        // No palette slot carries a hunk color: the marker keeps its bold only.
        StyleHint::DiffHunk => sgr(text, "1", None, background),
        StyleHint::MdBold => sgr(text, "1", Some(markdown.emphasis), background),
        StyleHint::MdItalic => sgr(text, "3", Some(markdown.emphasis), background),
        StyleHint::MdBoldItalic => sgr(text, "1;3", Some(markdown.emphasis), background),
        StyleHint::Meta | StyleHint::Muted => sgr(text, "2", Some(theme.muted), background),
        StyleHint::MdInlineCode => sgr(text, "", Some(markdown.inline_code), background),
        StyleHint::MdCodeKeyword => sgr(text, "", Some(markdown.code_keyword), background),
        StyleHint::MdCodeType => sgr(text, "", Some(markdown.code_type), background),
        StyleHint::MdCodeFunction => sgr(text, "", Some(markdown.code_function), background),
        StyleHint::MdCodeVariable => sgr(text, "", Some(markdown.code_variable), background),
        StyleHint::MdCodeConstant => sgr(text, "", Some(markdown.code_constant), background),
        StyleHint::MdCodeString => sgr(text, "", Some(markdown.code_string), background),
        StyleHint::MdCodeNumber => sgr(text, "", Some(markdown.code_number), background),
        StyleHint::MdCodeOperator => sgr(text, "", Some(markdown.code_operator), background),
        StyleHint::MdCodePunctuation => sgr(text, "", Some(markdown.code_punctuation), background),
        StyleHint::MdCodeComment => sgr(text, "3", Some(markdown.code_comment), background),
        StyleHint::MdHeading(level) => {
            // Index 0 is the generic heading slot; 1..=6 are the levels.
            let index = if (1..=6).contains(level) {
                usize::from(*level)
            } else {
                0
            };
            sgr(text, "1", Some(markdown.heading[index]), background)
        }
        StyleHint::MdLink => sgr(text, "", Some(markdown.link), background),
        StyleHint::MdLinkUrl => sgr(text, "3;4", Some(markdown.link_url), background),
        StyleHint::MdQuote => sgr(text, "", Some(markdown.quote), background),
        StyleHint::MdListMarker => sgr(text, "", Some(markdown.list_marker), background),
        StyleHint::Normal | StyleHint::Emphasis | StyleHint::Cancelled | StyleHint::MdCodePlain => {
            sgr(text, "", None, background)
        }
    }
}

// region:    --- Row painter

/// One content line's rows at `width`: the span text wrapped with the plain
/// backend's options, then every row's span slice styled per hint over the
/// line's diff band.
///
/// The wrapper's rows are contiguous substrings of the span text, so a forward
/// scan locates each row's byte range and the spans are sliced at it. Both
/// backends paint through this function, so their rows differ only in the
/// decoration each adds around them.
pub(crate) fn styled_rows(
    line: &ContentLine,
    width: usize,
    use_color: bool,
    theme: &Theme,
) -> Vec<String> {
    let text = rendered_line_to_plain_text(line);
    let rows = wrap_line(&text, width);
    let background = line
        .diff_tint
        .as_ref()
        .and_then(|tint| diff_tint_bg(tint, theme));
    if line.spans.len() <= 1 {
        let hint = line
            .spans
            .first()
            .map_or(StyleHint::Normal, |span| span.hint.clone());
        return rows
            .into_iter()
            .map(|row| style_text_on(&row, &hint, theme, use_color, background))
            .collect();
    }

    let mut cursor = 0usize;
    rows.into_iter()
        .map(|row| {
            let Some(start) = text[cursor..].find(row.as_str()).map(|rel| cursor + rel) else {
                return row;
            };
            let end = start + row.len();
            cursor = end;
            styled_slice(&line.spans, start, end, use_color, theme, background)
        })
        .collect()
}

/// One content line's spans painted as a single row, never wrapped.
///
/// The record-driven renderer writes to a stream whose column width it cannot
/// know, so it hands the line over whole and leaves the wrap to the terminal —
/// the one wrap the terminal performs at its own true width.
pub(crate) fn styled_line(line: &ContentLine, use_color: bool, theme: &Theme) -> String {
    let text = rendered_line_to_plain_text(line);
    let background = line
        .diff_tint
        .as_ref()
        .and_then(|tint| diff_tint_bg(tint, theme));
    styled_slice(&line.spans, 0, text.len(), use_color, theme, background)
}

/// The line-level background a diff tint names on this surface: the theme's add
/// and remove bands, and none for a context row.
///
/// `Context` carries no band here because the neutral theme view has no context
/// slot: `Theme` exposes the add and remove surfaces only, and every palette
/// resolves its own `diff_context` to `None`, so the TUI's resolution yields no
/// color either. A context row therefore keeps the terminal's background.
fn diff_tint_bg(tint: &DiffTint, theme: &Theme) -> Option<Color> {
    match tint {
        DiffTint::Add => Some(theme.diff_add_bg),
        DiffTint::Remove => Some(theme.diff_remove_bg),
        DiffTint::Context => None,
    }
}

/// The styled text covering byte range `[start, end)` of the joined span text,
/// each span's own foreground over `background`.
fn styled_slice(
    spans: &[Span],
    start: usize,
    end: usize,
    use_color: bool,
    theme: &Theme,
    background: Option<Color>,
) -> String {
    let mut styled = String::new();
    let mut offset = 0usize;
    for span in spans {
        let span_start = offset;
        let span_end = offset + span.text.len();
        offset = span_end;
        let from = start.max(span_start);
        let to = end.min(span_end);
        if from >= to {
            continue;
        }
        styled.push_str(&style_text_on(
            &span.text[from - span_start..to - span_start],
            &span.hint,
            theme,
            use_color,
            background,
        ));
    }
    styled
}

/// Greedy first-fit word wrap at `width` display columns. Returns at least one
/// row, so an empty input still renders as one empty row. The options mirror
/// the plain backend's wrap so both backends break lines at the same point, and
/// a measuring backend counts the same rows `styled_rows` paints.
pub(crate) fn wrap_line(text: &str, width: usize) -> Vec<String> {
    if text.is_empty() {
        return vec![String::new()];
    }
    textwrap::wrap(
        text,
        textwrap::Options::new(width).word_splitter(textwrap::WordSplitter::NoHyphenation),
    )
    .into_iter()
    .map(|row| row.into_owned())
    .collect()
}

// endregion: --- Row painter

// region:    --- Support

/// The escape wrapping `text`: the `attrs` codes in order, then the `fg`
/// foreground run and the `bg` background run, closed by a reset. A span with
/// nothing to paint — no attribute, no foreground, no background — is the text
/// alone.
fn sgr(text: &str, attrs: &str, fg: Option<Color>, bg: Option<Color>) -> String {
    let mut codes: Vec<String> = Vec::new();
    if !attrs.is_empty() {
        codes.push(attrs.to_string());
    }
    if let Some(color) = fg {
        codes.push(format!("38;2;{};{};{}", color.r, color.g, color.b));
    }
    if let Some(color) = bg {
        codes.push(format!("48;2;{};{};{}", color.r, color.g, color.b));
    }
    if codes.is_empty() {
        return text.to_string();
    }
    format!("\x1b[{}m{text}\x1b[0m", codes.join(";"))
}

// endregion: --- Support

#[cfg(test)]
#[path = "../test/ansi.rs"]
mod ansi_test;
