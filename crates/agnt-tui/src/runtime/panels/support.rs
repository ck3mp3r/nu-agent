use ratatui::text::{Line, Span};

use crate::runtime::status::format::ellipsize;

// region:    --- Types

/// The selection symbol every picker table paints in the selection column it
/// carves out before it lays out the data columns; its width is that column's
/// width.
pub(crate) const PICKER_HIGHLIGHT_SYMBOL: &str = "❯ ";

// endregion: --- Types

// region:    --- Functions

/// The rows a details pane claims at most: the ladder's ceiling, which a
/// surface asks its popup rect for before the inner height is known.
pub(in crate::runtime) const PANEL_DETAILS_MAX_ROWS: u16 = 6;

/// The rows a picker footer claims at most: the ladder's ceiling, which a
/// picker asks its popup rect for before the inner height is known.
pub(in crate::runtime) const PICKER_FOOTER_MAX_ROWS: u16 = 3;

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
        _ => PANEL_DETAILS_MAX_ROWS,
    }
}

pub(crate) fn picker_details_height_for_inner_height(inner_height: u16) -> u16 {
    match inner_height {
        0..=7 => 0,
        8..=12 => 2,
        _ => PICKER_FOOTER_MAX_ROWS,
    }
}

/// The smallest popup inner height the details ladder gives `rows` rows to:
/// the inverse of [`details_height_for_inner_height`]. A surface that measures
/// its details pane before its popup resolves asks its rect for this height, so
/// the ladder hands the pane the rows it measured.
pub(in crate::runtime) fn details_inner_height_for_rows(rows: u16) -> u16 {
    ladder_inner_height_for_rows(rows, details_height_for_inner_height)
}

/// The smallest popup inner height the picker footer ladder gives `rows` rows
/// to: the inverse of [`picker_details_height_for_inner_height`].
pub(in crate::runtime) fn picker_inner_height_for_rows(rows: u16) -> u16 {
    ladder_inner_height_for_rows(rows, picker_details_height_for_inner_height)
}

/// Navigation keys every picker shows on its hint row.
pub(in crate::runtime) fn picker_action_keys() -> &'static str {
    "↑/↓ · Tab/Enter · Esc"
}

/// The hint line a picker shows above its table: the literal prefix and the
/// query the user has typed so far.
pub(in crate::runtime) fn picker_query_line(query: &str) -> String {
    format!("Query: {query}")
}

/// The hint line a picker shows above its table, bounded to `row_width` display
/// columns: the navigation keys first — they are stable — then `tail`, the
/// query line or the surface's own prompt.
pub(in crate::runtime) fn picker_hint_line(tail: &str, row_width: u16) -> String {
    let line = format!("{} · {tail}", picker_action_keys());
    ellipsize(&line, usize::from(row_width))
}

/// The hint line a picker shows for its typed query: the navigation keys, then
/// `Query: <query>`, bounded to `row_width` display columns.
pub(in crate::runtime) fn picker_query_hint_line(query: &str, row_width: u16) -> String {
    picker_hint_line(&picker_query_line(query), row_width)
}

/// A popup title: the base label with its optional overflow cue joined into
/// `{base} ({cue})`, bounded to the popup's title row. The row spans the popup
/// width minus the two border corners, and a block title past that width
/// hard-clips without a marker.
pub(in crate::runtime) fn popup_title(base: &str, cue: Option<&str>, popup_width: u16) -> String {
    let title = match cue {
        Some(cue) => format!("{base} ({cue})"),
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

/// The smallest inner height `ladder` maps to at least `rows` rows.
fn ladder_inner_height_for_rows(rows: u16, ladder: fn(u16) -> u16) -> u16 {
    let mut inner = 0u16;
    while ladder(inner) < rows && inner < u16::MAX {
        inner += 1;
    }
    inner
}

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
pub(in crate::runtime) fn slice_line_spans(
    spans: &[Span<'static>],
    start: usize,
    end: usize,
) -> Vec<Span<'static>> {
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
