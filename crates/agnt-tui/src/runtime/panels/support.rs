use ratatui::text::{Line, Span};

use crate::runtime::status::format::ellipsize;

// region:    --- Types

/// The selection symbol every picker table paints in the selection column it
/// carves out before it lays out the data columns; its width is that column's
/// width.
pub(crate) const PICKER_HIGHLIGHT_SYMBOL: &str = "❯ ";

// endregion: --- Types

// region:    --- Functions

/// The rows a details pane claims for a popup inner height: the ladder the MCP
/// and plugin panes both follow, so their tables claim the same rows at every
/// popup height.
pub(crate) fn details_height_for_inner_height(inner_height: u16) -> u16 {
    match inner_height {
        0..=4 => 0,
        5 => 1,
        6..=7 => 2,
        8..=9 => 3,
        10..=11 => 4,
        12..=13 => 5,
        _ => 6,
    }
}

pub(crate) fn picker_details_height_for_inner_height(inner_height: u16) -> u16 {
    match inner_height {
        0..=7 => 0,
        8..=12 => 2,
        _ => 3,
    }
}

/// Navigation keys every picker shows in its title.
pub(in crate::runtime) fn picker_action_keys() -> &'static str {
    "↑/↓ · Tab/Enter · Esc"
}

/// The hint line a picker shows above its table: the literal prefix and the
/// query the user has typed so far.
pub(in crate::runtime) fn picker_query_line(query: &str) -> String {
    format!("Query: {query}")
}

/// A popup title: the base label with its optional navigation keys and
/// optional overflow cue joined into `{base} ({keys} · {cue})`, bounded to the
/// popup's title row. The row spans the popup width minus the two border
/// corners, and a block title past that width hard-clips without a marker.
pub(in crate::runtime) fn popup_title(
    base: &str,
    keys: Option<&str>,
    cue: Option<&str>,
    popup_width: u16,
) -> String {
    let hint = match (keys, cue) {
        (Some(keys), Some(cue)) => Some(format!("{keys} · {cue}")),
        (Some(keys), None) => Some(keys.to_string()),
        (None, Some(cue)) => Some(cue.to_string()),
        (None, None) => None,
    };
    let title = match hint {
        Some(hint) => format!("{base} ({hint})"),
        None => base.to_string(),
    };
    ellipsize(&title, popup_width.saturating_sub(2) as usize)
}

/// Wrap every panel line to `width` display columns so the lines returned here
/// are exactly the rows the panel paints: the render drops `Paragraph`'s own
/// wrap and the scroll math counts these lines.
pub(in crate::runtime) fn wrap_panel_lines(
    lines: Vec<Line<'static>>,
    width: u16,
) -> Vec<Line<'static>> {
    lines
        .into_iter()
        .flat_map(|line| wrap_panel_line(line, width))
        .collect()
}

/// The greedy first-fit wrap shared by the pickers' footer and the MCP
/// details rows: breaks on ASCII spaces only and splits overlong words at the
/// column boundary — the same fill ratatui's `Wrap` uses — so text with no
/// spaces (a model identity, a long error) keeps every character across rows
/// instead of breaking at a `/` or `-` separator.
pub(crate) fn wrap_at_ascii_spaces(text: &str, width: u16) -> Vec<String> {
    textwrap::wrap(
        text,
        textwrap::Options::new(usize::from(width.max(1)))
            .word_separator(textwrap::WordSeparator::AsciiSpace)
            .word_splitter(textwrap::WordSplitter::NoHyphenation),
    )
    .into_iter()
    .map(|line| line.into_owned())
    .collect()
}

// endregion: --- Functions

// region:    --- Support

/// Wrap one rendered line to `width` display columns, keeping each span's
/// style: the wrapped rows are byte substrings of the joined span text, so the
/// forward scan slices the original spans at each row's range.
fn wrap_panel_line(line: Line<'static>, width: u16) -> Vec<Line<'static>> {
    let width_cells = usize::from(width.max(1));
    if line.width() <= width_cells {
        return vec![line];
    }

    let text = line.to_string();
    let mut rows = Vec::new();
    let mut cursor = 0usize;
    for row in wrap_at_ascii_spaces(&text, width) {
        if row.is_empty() {
            rows.push(Line::default());
            continue;
        }
        let Some(start) = text[cursor..].find(&row).map(|rel| cursor + rel) else {
            rows.push(Line::from(row));
            continue;
        };
        let end = start + row.len();
        cursor = end;
        rows.push(Line::from(slice_line_spans(&line.spans, start, end)));
    }
    rows
}

/// The spans covering byte range `[start, end)` of the joined span text.
fn slice_line_spans(spans: &[Span<'static>], start: usize, end: usize) -> Vec<Span<'static>> {
    let mut result = Vec::new();
    let mut offset = 0usize;
    for span in spans {
        let span_start = offset;
        let span_end = offset + span.content.len();
        offset = span_end;
        let from = start.max(span_start);
        let to = end.min(span_end);
        if from >= to {
            continue;
        }
        result.push(Span::styled(
            span.content[from - span_start..to - span_start].to_string(),
            span.style,
        ));
    }
    result
}

// endregion: --- Support
