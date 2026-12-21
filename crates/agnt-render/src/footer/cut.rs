//! The footer's cutting arithmetic: what a segment's bytes are when the width cannot
//! hold them whole, and the words its numbers are spelled in.
//!
//! Every measure here is display columns, never bytes or characters: a glyph may take
//! two cells or none, and a terminal wraps on cells.

use std::borrow::Cow;

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::{FooterPart, FooterSegment, SEPARATOR};

// region:    --- Cutting

/// `input` cut to `max_chars` display columns from its tail, with the ASCII
/// ellipsis in front of what was kept.
///
/// A label is named by its end, so the tail is the part worth keeping. A budget
/// of three columns or less has no room for the mark and what it would keep, so
/// the row is dots alone.
pub(super) fn tail_ellipsize(input: &str, max_chars: usize) -> String {
    let input = without_c0_controls(input);
    let input = input.as_ref();

    if UnicodeWidthStr::width(input) <= max_chars {
        return input.to_string();
    }

    if max_chars == 0 {
        return String::new();
    }

    if max_chars <= 3 {
        return ".".repeat(max_chars);
    }

    let keep = max_chars - 3;
    let mut start = input.len();
    let mut width = 0usize;
    for (idx, ch) in input.char_indices().rev() {
        let char_width = UnicodeWidthChar::width(ch).unwrap_or(0);
        if width + char_width > keep {
            break;
        }
        width += char_width;
        start = idx;
    }
    format!("...{}", &input[start..])
}

/// `slug` shaped to `budget` display columns from its front: whole leading
/// `/`-separated parts drop first with no marker, and the part that then
/// remains alone is cut by [`tail_ellipsize`] with its mark.
///
/// An identity is named by its last part, so a narrow budget spends the
/// leading path first and keeps the name whole while a part can still drop.
pub(crate) fn front_truncate_slug(slug: &str, budget: usize) -> String {
    let slug = without_c0_controls(slug);
    let slug = slug.as_ref();

    if UnicodeWidthStr::width(slug) <= budget {
        return slug.to_string();
    }

    let parts: Vec<&str> = slug.split('/').collect();
    for start in 1..parts.len() {
        let rest = parts[start..].join("/");
        if UnicodeWidthStr::width(rest.as_str()) <= budget {
            return rest;
        }
    }
    tail_ellipsize(parts.last().copied().unwrap_or(slug), budget)
}

/// `segments` cut at `width` display columns: the whole segments that fit, then
/// the one the cut lands in, cut at the columns it has left.
pub(super) fn cut_segments(segments: Vec<FooterSegment>, width: usize) -> Vec<FooterSegment> {
    let mut cut = Vec::with_capacity(segments.len());
    let mut left = width;
    for segment in segments {
        let spent = display_width(&segment.text);
        if spent <= left {
            left -= spent;
            cut.push(segment);
            continue;
        }
        if left > 0 {
            cut.push(FooterSegment {
                part: segment.part,
                text: truncate_width(&segment.text, left),
            });
        }
        break;
    }
    cut
}

/// `segments` cut at `width` display columns from their front: the whole segments
/// that fit, read from the last backwards, then the one the cut lands in, cut at the
/// columns it has left.
///
/// The right end is read from its end — the path a session works in — so a cut that
/// cannot be avoided keeps its tail, which is where a right-aligned row's ink stands.
pub(super) fn cut_segments_from_front(
    segments: Vec<FooterSegment>,
    width: usize,
) -> Vec<FooterSegment> {
    let mut kept: Vec<FooterSegment> = Vec::with_capacity(segments.len());
    let mut left = width;
    for segment in segments.into_iter().rev() {
        let spent = display_width(&segment.text);
        if spent <= left {
            left -= spent;
            kept.push(segment);
            continue;
        }
        if left > 0 {
            kept.push(FooterSegment {
                part: segment.part,
                text: truncate_tail_width(&segment.text, left),
            });
        }
        break;
    }
    kept.reverse();
    kept
}

// endregion: --- Cutting

// region:    --- Numbers

/// A token count as the footer prints it: whole tokens below a thousand, one
/// decimal place in thousands and millions.
pub(super) fn compact_token_count(value: u64) -> String {
    if value < 1_000 {
        return value.to_string();
    }

    if value < 1_000_000 {
        return compact_scaled(value, 1_000, "k");
    }

    if value < 1_000_000_000 {
        return compact_scaled(value, 1_000_000, "M");
    }

    value.to_string()
}

/// A cost in USD: tenths of a cent below a dollar, cents above.
pub(super) fn dollars_label(cost: f64) -> String {
    if cost < 1.0 {
        format!("${cost:.3}")
    } else {
        format!("${cost:.2}")
    }
}

/// `value` in `suffix` units, to one decimal place, with a whole count left
/// whole.
fn compact_scaled(value: u64, divisor: u64, suffix: &str) -> String {
    let tenths = ((value as u128).saturating_mul(10) / (divisor as u128)) as u64;
    let whole = tenths / 10;
    let frac = tenths % 10;
    if frac == 0 {
        format!("{whole}{suffix}")
    } else {
        format!("{whole}.{frac}{suffix}")
    }
}

// endregion: --- Numbers

// region:    --- Segments

/// One segment that separates the segments either side of it.
pub(super) fn separator() -> FooterSegment {
    FooterSegment {
        part: FooterPart::Separator,
        text: SEPARATOR.to_string(),
    }
}

/// The segments' texts, in order.
pub(super) fn joined(segments: &[FooterSegment]) -> String {
    segments
        .iter()
        .map(|segment| segment.text.as_str())
        .collect()
}

/// The columns `text` takes on the terminal.
pub(super) fn display_width(text: &str) -> usize {
    UnicodeWidthStr::width(text)
}

// endregion: --- Segments

// region:    --- Support

/// True for a C0 control byte or DEL. Neither has a cell of its own, so a string
/// that carries one cannot be a single terminal row.
fn is_c0_control(ch: char) -> bool {
    ch < '\u{20}' || ch == '\u{7f}'
}

fn without_c0_controls(text: &str) -> Cow<'_, str> {
    if text.chars().any(is_c0_control) {
        Cow::Owned(text.chars().filter(|ch| !is_c0_control(*ch)).collect())
    } else {
        Cow::Borrowed(text)
    }
}

fn char_width(ch: char) -> usize {
    UnicodeWidthChar::width(ch).unwrap_or(0)
}

/// `text` cut at `width` display columns: the head that fits.
fn truncate_width(text: &str, width: usize) -> String {
    let mut cut = String::with_capacity(text.len());
    let mut column = 0;
    for ch in text.chars() {
        let cells = char_width(ch);
        if column + cells > width {
            break;
        }
        cut.push(ch);
        column += cells;
    }
    cut
}

/// `text` cut at `width` display columns: the tail that fits.
fn truncate_tail_width(text: &str, width: usize) -> String {
    let mut tail = Vec::new();
    let mut column = 0;
    for ch in text.chars().rev() {
        let cells = char_width(ch);
        if column + cells > width {
            break;
        }
        column += cells;
        tail.push(ch);
    }
    tail.into_iter().rev().collect()
}

// endregion: --- Support
