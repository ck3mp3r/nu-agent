//! The reasoning family widget: a model call's thinking rail.
//!
//! One reasoning entry for a call's whole reasoning. While the call streams it
//! is the name and a live indicator; the settle fills the one-liner (the call's
//! elapsed thinking time, or the withheld placeholder of a redacted block) and
//! stops the glyph. A rail the surface has open draws the full text under that
//! line, in place: the transcript re-flows around it, and closing it puts the
//! one-liner back.

use agnt_render::catalog::{CallLineRow, LaneKind, LaneLine};
use agnt_render::transcript::entry::ReasoningEntry;
use agnt_render::transcript::ir::{ContentLine, StyleHint};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::components::{lane_marker_style, lane_text_style, status_style};
use super::text::{RowPaint, VisualRow, paint_row, wrap_line};
use super::{PaintCtx, PaneWidget};

// region:    --- Types

/// One reasoning rail: the call line and, when the surface has it open, the
/// full thinking text below it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ReasoningWidget<'a> {
    pub entry: &'a ReasoningEntry,
    /// Whether the surface has this rail open. Selection state, never the
    /// entry's own: the same entry draws either way.
    pub expanded: bool,
}

// endregion: --- Types

// region:    --- Support

/// The label the rail's call line carries. Display vocabulary lives in the
/// drawer, so each backend owns its own word for it.
const REASONING_NAME: &str = "Thinking";

impl ReasoningWidget<'_> {
    fn lane(&self) -> LaneLine {
        LaneLine::new(LaneKind::Reasoning)
    }

    /// The row the rail renders: the name and, once settled, its summary.
    fn call_line(&self) -> CallLineRow {
        CallLineRow::new(
            REASONING_NAME,
            self.entry.summary(),
            Some(self.entry.status),
        )
    }

    /// The call line's wrap budget: the status indicator takes its columns on
    /// row 0, so every call row wraps short of it — the task lane's rule.
    fn call_rows(&self, width: usize) -> Vec<VisualRow> {
        let content = ContentLine::from_spans(self.call_line().spans());
        wrap_line(&content, self.budget(width))
    }

    /// The content budget a rail row wraps to: the pane width less the gutter
    /// and the status indicator's columns on row 0.
    fn budget(&self, width: usize) -> usize {
        crate::state::code_block::content_wrap_width(width, true, self.lane().prefix_width())
    }

    /// The full thinking text, one row per wrapped source line. A withheld or
    /// unmeasured rail has no text to draw: the one-liner is the whole entry.
    fn text_rows(&self, width: usize) -> Vec<VisualRow> {
        if !self.expanded {
            return Vec::new();
        }
        let Some(text) = self.entry.thinking.as_deref() else {
            return Vec::new();
        };
        let budget = self.budget(width);
        text.lines()
            .map(|line| ContentLine::single(line.to_string(), StyleHint::Muted))
            .flat_map(|line| wrap_line(&line, budget))
            .collect()
    }
}

// endregion:    --- Support

// region:    --- PaneWidget

impl PaneWidget for ReasoningWidget<'_> {
    fn measure(&self, width: usize) -> usize {
        self.call_rows(width).len().max(1) + self.text_rows(width).len()
    }

    fn paint(&self, area: Rect, buf: &mut Buffer, ctx: PaintCtx<'_>) {
        let lane = self.lane();
        let width = usize::from(area.width);
        let base = lane_text_style(lane.kind, ctx.theme);
        let marker = lane_marker_style(lane.kind, ctx.theme);
        let call = self.call_line();
        let indicator = call
            .indicator(ctx.now_millis)
            .map(|glyph| format!("{glyph} "));
        let status = status_style(self.entry.status, ctx.theme);

        let mut y = area.y;
        for (row_index, spans) in self.call_rows(width).into_iter().enumerate() {
            if y >= area.bottom() {
                return;
            }
            let continuation = row_index > 0;
            let gutter = lane.prefix(continuation);
            let leading = if continuation {
                None
            } else {
                indicator.as_deref().map(|text| (text, status))
            };
            paint_row(
                buf,
                y,
                width,
                &RowPaint {
                    gutter: Some((&gutter, marker)),
                    leading,
                    spans: &spans,
                    base,
                    bg: None,
                },
                ctx.theme,
            );
            y = y.saturating_add(1);
        }
        // The expansion draws the full thinking text below the one-liner, on the
        // same gutter: the rows measure() counted are the rows painted here.
        for spans in self.text_rows(width) {
            if y >= area.bottom() {
                return;
            }
            let gutter = lane.prefix(true);
            paint_row(
                buf,
                y,
                width,
                &RowPaint {
                    gutter: Some((&gutter, marker)),
                    leading: None,
                    spans: &spans,
                    base,
                    bg: None,
                },
                ctx.theme,
            );
            y = y.saturating_add(1);
        }
    }
}

// endregion: --- PaneWidget
