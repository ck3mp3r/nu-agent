//! The wrapper: one content line broken into the visual rows it paints at a
//! width, each row's spans in order.

use crate::transcript::ir::{ContentLine, Span};

// region:    --- Wrap

/// Wrap one content line into the visual rows it paints at `width` display
/// columns: each row's spans, in order. An empty line still costs one row.
///
/// Single-span lines wrap one-to-one. Multi-span lines wrap on the joined span
/// text; the wrapper's rows are contiguous substrings of that text, so a forward
/// scan locates each row's byte range and the original spans are sliced at it.
/// `hang_indent` indents continuation rows as plain spaces.
pub(crate) fn wrap_line(line: &ContentLine, width: usize) -> Vec<Vec<Span>> {
    let width = width.max(1);
    let hang = line.hang_indent.min(width.saturating_sub(1));
    let text_width = width - hang;
    let spans = &line.spans;

    if spans.is_empty() {
        return vec![Vec::new()];
    }

    if spans.len() == 1 {
        let hint = spans[0].hint.clone();
        return wrap_text(&spans[0].text, text_width)
            .into_iter()
            .enumerate()
            .map(|(row_index, row)| {
                let mut row_spans = Vec::new();
                if row_index > 0 && hang > 0 {
                    row_spans.push(Span::normal(" ".repeat(hang)));
                }
                row_spans.push(Span::new(row, hint.clone()));
                row_spans
            })
            .collect();
    }

    let full_text: String = spans.iter().map(|span| span.text.as_str()).collect();
    let mut cursor = 0usize;
    let rows: Vec<Vec<Span>> = wrap_text(&full_text, text_width)
        .into_iter()
        .enumerate()
        .map(|(row_index, row)| {
            let mut row_spans = Vec::new();
            if row_index > 0 && hang > 0 {
                row_spans.push(Span::normal(" ".repeat(hang)));
            }
            let Some(start) = full_text[cursor..]
                .find(row.as_str())
                .map(|rel| cursor + rel)
            else {
                row_spans.push(Span::normal(row));
                return row_spans;
            };
            let end = start + row.len();
            cursor = end;
            row_spans.extend(sliced_spans(spans, start, end));
            row_spans
        })
        .collect();

    if rows.is_empty() {
        return vec![Vec::new()];
    }
    rows
}

/// Greedy first-fit word wrap at `width` display columns. Returns no row for an
/// empty input: the line it came from still costs its own one row.
fn wrap_text(text: &str, width: usize) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    textwrap::wrap(
        text,
        textwrap::Options::new(width).word_splitter(textwrap::WordSplitter::NoHyphenation),
    )
    .into_iter()
    .map(|row| row.into_owned())
    .collect()
}

/// The spans covering byte range `[start, end)` of the joined span text.
fn sliced_spans(spans: &[Span], start: usize, end: usize) -> Vec<Span> {
    let mut result = Vec::new();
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
        result.push(Span::new(
            span.text[from - span_start..to - span_start].to_string(),
            span.hint.clone(),
        ));
    }
    result
}

// endregion: --- Wrap
