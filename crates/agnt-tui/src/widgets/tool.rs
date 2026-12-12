//! The tool family widget: the call line and the display body.
//!
//! One tool entry for a call's whole life. The call line stays untinted; the
//! display body is whatever `Display::render` hands the widget — the rows and the
//! band flag are the display's own decision, so this widget matches no content kind
//! and reads no predicate. The body reads the entry's unified display slot,
//! `result.or(preview)`: the gate preview shows while the call is pending, the
//! completion result takes over, and the preview persists when the completion
//! carries no display.

use agnt_render::catalog::{CallLineRow, CodeSurface, DisplayRender, LaneKind, LaneLine};
use agnt_render::tool_view::ToolView;
use agnt_render::transcript::entry::ToolEntry;
use agnt_render::transcript::ir::{ContentLine, Display};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::components::{CodeSurfaceWidget, lane_marker_style, lane_text_style, status_style};
use super::text::{RowPaint, VisualRow, paint_row, wrap_line};
use super::{PaintCtx, PaneWidget};

// region:    --- Types

/// One tool call: its call line and its display body.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ToolWidget<'a> {
    pub entry: &'a ToolEntry,
}

// endregion: --- Types

// region:    --- Support

impl ToolWidget<'_> {
    fn lane(&self) -> LaneLine {
        LaneLine::new(LaneKind::Tool)
    }

    /// The rail the widget prints. A call whose content takes the rail's place —
    /// a card, or the completion body that replaced it — prints the compact
    /// identity alone, with no summary span beside it. Every other call keeps
    /// the drawn call line, whose text is where its arguments show.
    ///
    /// The summary is the entry's own when the entry derives one — the `nu`
    /// rail's timing line — and the call's drawn line otherwise.
    fn call_line(&self) -> CallLineRow {
        let summary = self
            .entry
            .nu_summary()
            .unwrap_or_else(|| self.entry.call.call_line());
        match self.entry.call.identity_rail(self.display().is_some()) {
            Some(identity) => CallLineRow::new(identity, String::new(), Some(self.entry.status)),
            None => CallLineRow::new(
                self.entry.call.name.0.clone(),
                summary,
                Some(self.entry.status),
            ),
        }
    }

    /// The display the body renders: the entry's unified display slot.
    ///
    /// The result takes over at completion; the preview shows while the call
    /// is pending and persists when the completion carries no display. One
    /// slot, so the completion body paints once — from the entry itself.
    fn display(&self) -> Option<&Display> {
        self.entry.display()
    }

    /// The body rows and their band, as the display rendered them. A call with no
    /// display renders no rows and bands nothing.
    fn body(&self) -> DisplayRender {
        self.display()
            .map(Display::render)
            .unwrap_or(DisplayRender {
                rows: CodeSurface::new(Vec::new()),
                banded: false,
            })
    }

    /// The call line's wrap budget: the status indicator takes its columns on
    /// row 0, so every call row wraps short of it.
    fn call_budget(&self, width: usize) -> usize {
        crate::state::code_block::content_wrap_width(width, true, self.lane().prefix_width())
    }

    fn call_rows(&self, width: usize) -> Vec<VisualRow> {
        let content = ContentLine::from_spans(self.call_line().spans());
        wrap_line(&content, self.call_budget(width))
    }
}

// endregion: --- Support

// region:    --- PaneWidget

impl PaneWidget for ToolWidget<'_> {
    fn measure(&self, width: usize) -> usize {
        let gutter_width = self.lane().prefix_width();
        let body = self.body();
        let body_rows = CodeSurfaceWidget {
            surface: &body.rows,
            gutter_width,
            band: body.banded,
        }
        .measure(width);
        self.call_rows(width).len() + body_rows
    }

    fn paint(&self, area: Rect, buf: &mut Buffer, ctx: PaintCtx<'_>) {
        let lane = self.lane();
        let width = usize::from(area.width);
        let gutter_width = lane.prefix_width();
        let base = lane_text_style(lane.kind, ctx.theme);
        let marker = lane_marker_style(lane.kind, ctx.theme);
        let call = self.call_line();
        let indicator = call
            .indicator(ctx.now_millis)
            .map(|glyph| format!("{glyph} "));
        let status = status_style(self.entry.status, ctx.theme);
        let body = self.body();

        // The call line always opens the entry and stays untinted; the display
        // body follows it.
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

        let widget = CodeSurfaceWidget {
            surface: &body.rows,
            gutter_width,
            band: body.banded,
        };
        let rows = widget.measure(width);
        let rect = Rect {
            x: area.x,
            y,
            width: area.width,
            height: u16::try_from(rows).unwrap_or(u16::MAX),
        };
        widget.paint(rect, buf, ctx);
    }
}

// endregion: --- PaneWidget
