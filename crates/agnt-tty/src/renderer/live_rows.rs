//! The rows this surface keeps live while a call runs: the streamed markdown
//! block, the spinner line, and the thinking rail.
//!
//! They all own the same terminal line, so they share one cursor discipline here:
//! whoever paints clears the line first, and the last of them to settle leaves a
//! finished row behind. The rest of the renderer only decides *when* to call
//! these; the rows themselves are the shared projections'.

use std::io::Write;

use agnt_render::catalog::{LaneKind, content_wrap_width};
use agnt_render::tool_view::ToolView;
use agnt_render::transcript::entry::ReasoningEntry;
use agnt_render::transcript::ir::StyleHint;
use agnt_render::transcript::renderer::ItemStatus;

use crate::view::{TtyView, headed_rows, row_head};

use super::StderrUiRenderer;
use super::backend::assistant_head;
use super::streamed_markdown::StreamedMarkdown;

impl<W: Write> StderrUiRenderer<W> {
    pub(super) fn clear_spinner_line(&mut self) {
        let _ = self.writer.write_all(b"\r\x1b[2K");
        for _ in 1..self.live_rows {
            let _ = self.writer.write_all(b"\x1b[1A\r\x1b[2K");
        }
        self.live_rows = 0;
    }

    /// Paint the streamed block's newly closed rows, styled by the shared
    /// painter. `settled` says the call is over, so the projection's last row is
    /// final too; while the call streams that row is left off screen, because a
    /// later chunk can still extend it.
    pub(super) fn paint_streamed(&mut self, settled: bool) {
        if !self.streaming_started && self.streaming_printed_len == 0 {
            return;
        }
        // The block on this surface IS the turn's answer, so its first painted
        // row is where the assistant's attribution goes. Nothing is read off the
        // text: the state that says "this is the answer" is the surface's own.
        let opening = self.streamed.is_empty();
        let safe = &self.stream_markdown[..self.stream_safe_len];
        let width = self.stream_width();
        let painted = if settled {
            self.streamed
                .finish(safe, width, &self.theme, self.use_color)
        } else {
            self.streamed
                .paint(safe, width, &self.theme, self.use_color)
        };
        if painted.is_empty() {
            return;
        }
        // The first painted row takes the line the spinner owns: until then the
        // spinner is this block's only feedback.
        if self.spinner.is_active() {
            self.clear_spinner_line();
            self.spinner.stop();
        }
        if opening {
            let head =
                StyleHint::Normal.style(&assistant_head(), &self.theme, self.use_color, None);
            let _ = self.writer.write_all(head.as_bytes());
        }
        let _ = self.writer.write_all(painted.as_bytes());
        let _ = self.writer.flush();
    }

    /// The columns the streamed block's content projects at: the paint width less
    /// the lane head and the right margin — the budget the settled assistant entry
    /// wraps at, so the live block and the row it settles into cannot disagree on a
    /// table's column widths.
    fn stream_width(&self) -> usize {
        content_wrap_width(self.columns, false, LaneKind::Assistant.prefix_width())
    }

    /// Close the streamed block: whatever the buffer still holds joins the
    /// markdown, the block's last row is painted, and the next block starts on a
    /// clean cursor.
    pub(super) fn reset_streaming(&mut self) {
        self.close_rail();
        self.stream_safe_len += self.markdown_buffer.flush().len();
        self.paint_streamed(true);
        self.streaming_started = false;
        self.streaming_printed_len = 0;
        self.stream_safe_len = 0;
        self.stream_markdown.clear();
        self.streamed = StreamedMarkdown::default();
        self.markdown_buffer.reset();
    }

    pub(super) fn draw_spinner(&mut self) {
        if self.spinner.is_enabled() && self.spinner.is_active() {
            self.clear_spinner_line();
            let rows = self.running_rows();
            self.live_rows = rows.len();
            let _ = self.writer.write_all(rows.join("\n").as_bytes());
        }
    }

    /// Close the live rail row: its line belongs to whatever draws next. A rail
    /// whose call ends without a settle leaves no one-liner behind, because no
    /// record stated a measure to show.
    pub(super) fn close_rail(&mut self) {
        if !self.rail_open {
            return;
        }
        self.rail_open = false;
        if self.spinner.is_active() {
            self.clear_spinner_line();
            self.spinner.stop();
        }
    }

    /// The clock reading the shared status glyphs animate at.
    pub(super) fn now_millis(&self) -> u128 {
        self.started_at.elapsed().as_millis()
    }

    /// The rows this surface keeps live while a call runs: the lane's own head
    /// and the status glyph in front of what the call is doing — the tool's own
    /// call rows, or the reasoning rail's name.
    fn running_rows(&self) -> Vec<String> {
        let now_millis = self.now_millis();
        let glyph = ItemStatus::InProgress.indicator_char(now_millis);
        if let Some(call) = &self.active_call {
            let lines = call.call_rows(false, &call.call_text(), None);
            return headed_rows(
                &lines,
                LaneKind::Tool,
                glyph,
                ItemStatus::InProgress.hint(),
                self.use_color,
                &self.theme,
            );
        }
        let head = row_head(LaneKind::Reasoning, Some(glyph), false);
        if self.rail_open {
            let line = self.rail_entry().call_row();
            let rail = line.styled_line(self.use_color, &self.theme);
            let head = line.styled_head(&head, self.use_color, &self.theme);
            return vec![format!("{head}{rail}")];
        }
        vec![head.gutter()]
    }

    /// The rail entry a live record derives: the status this surface knows, and
    /// no measure — a live record carries none.
    fn rail_entry(&self) -> ReasoningEntry {
        ReasoningEntry {
            status: ItemStatus::InProgress,
            thinking: None,
            redacted: false,
            elapsed_millis: None,
        }
    }
}
