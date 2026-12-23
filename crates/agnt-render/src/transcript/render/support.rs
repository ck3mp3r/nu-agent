//! The row shapers the families share: the wrapped rows of a line list, the
//! margin and spacer rows, a row head with its status glyph, and the text → line
//! transform a notice and a banner both read.

use crate::catalog::{LaneKind, LaneLine, RowHead};
use crate::transcript::entry::{FooterFacts, MessageEntry};
use crate::transcript::ir::{ContentLine, RowSurface, Span, StyleHint};
use crate::transcript::renderer::ItemStatus;

use super::row::RowIR;
use super::wrap::wrap_line;

// region:    --- Families (support)

/// The rows of `lines` at `budget`: every line wrapped, each row headed by
/// `head` with the row's continuation state — false only on the block's own
/// first row.
pub(super) fn content_rows(
    lane: LaneKind,
    lines: &[ContentLine],
    budget: usize,
    head: impl Fn(bool) -> RowHead,
) -> Vec<RowIR> {
    let mut rows = Vec::new();
    for (line_index, line) in lines.iter().enumerate() {
        for (row_index, spans) in wrap_line(line, budget).into_iter().enumerate() {
            let continuation = line_index > 0 || row_index > 0;
            rows.push(RowIR {
                lane: Some(lane),
                head: head(continuation),
                line: line.wrapped_row(spans),
                wrapped: row_index > 0,
            });
        }
    }
    rows
}

/// The display body's rows at `width`: the display's own projection, each row
/// wrapped at the budget a body row gets. The projection names the band's
/// surface on every row a banded body paints, so the band is read here, once.
pub(super) fn body_rows(
    lane: LaneKind,
    lane_line: LaneLine,
    lines: &[ContentLine],
    width: usize,
) -> Vec<RowIR> {
    content_rows(lane, lines, lane.body_budget(width), |_| {
        lane_line.head(None, true)
    })
}

/// The footer's pair below the prose: the margin row that separates it from the
/// body and the right-aligned, dimmed composition — or none when the entry
/// carries no fact to close it with.
pub(super) fn footer_rows(entry: &MessageEntry, budget: usize) -> Vec<RowIR> {
    if !entry.has_footer() {
        return Vec::new();
    }
    let Some(footer) = FooterFacts::of_message(entry).row_text(budget) else {
        return Vec::new();
    };
    let head = LaneLine::new(LaneKind::User).head(None, true);
    vec![
        RowIR {
            lane: Some(LaneKind::User),
            head: head.clone(),
            line: blank_line(RowSurface::User),
            wrapped: false,
        },
        RowIR {
            lane: Some(LaneKind::User),
            head,
            line: ContentLine {
                surface: Some(RowSurface::User),
                ..ContentLine::from_spans(vec![Span::new(footer, StyleHint::Muted)])
            },
            wrapped: false,
        },
    ]
}

/// The user block's own margin row: no word on it, painted on the block's
/// surface, carrying its rail — so the box reads as one region and its gutter
/// runs unbroken to the frame's edge.
pub(super) fn user_margin_row() -> RowIR {
    let lane = LaneKind::User;
    RowIR {
        lane: Some(lane),
        head: LaneLine::new(lane).head(None, true),
        line: blank_line(RowSurface::User),
        wrapped: false,
    }
}

/// A row of `surface` with no word on it and no head: the margin a band opens
/// and closes with, as wide as the surface it is painted on.
pub(super) fn surface_row(lane: LaneKind, surface: RowSurface) -> RowIR {
    RowIR {
        lane: Some(lane),
        head: RowHead::none(),
        line: blank_line(surface),
        wrapped: false,
    }
}

/// A line of no spans on `surface`: its cells are the surface's own, so each
/// encoder fills the width from what it paints rather than from a word.
fn blank_line(surface: RowSurface) -> ContentLine {
    ContentLine {
        surface: Some(surface),
        ..ContentLine::empty()
    }
}

/// The lane's row head with the status glyph a row of `status` draws: the glyph
/// stands on the block's first row only, and it wears the accent of the mark it
/// stands for.
pub(super) fn head_with_glyph(
    lane_line: LaneLine,
    status: Option<ItemStatus>,
    now_millis: u128,
    continuation: bool,
) -> RowHead {
    if let Some(status) = status
        && !continuation
    {
        return lane_line
            .head(Some(status.indicator_char(now_millis)), continuation)
            .with_glyph_hint(status.hint());
    }
    lane_line.head(None, continuation)
}

/// One content line per source line; an empty text still yields one row.
///
/// A notice and a banner are both `text` a producer already wrote, so both read
/// it through the one transform: no reflow, no highlight, one row per line.
pub(crate) fn text_lines(text: &str) -> Vec<ContentLine> {
    if text.is_empty() {
        return vec![ContentLine::empty()];
    }
    text.lines()
        .map(|line| ContentLine::single(line.to_string(), StyleHint::Normal))
        .collect()
}

// endregion: --- Families (support)
