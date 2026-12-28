//! The offscreen transcript windowing the yank payload is built from.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::runtime::render::RowCache;
use crate::runtime::render::current_time_millis;
use crate::runtime::render::transcript::PaintWindow;
use crate::view::TuiView;

use super::AppState;

impl AppState {
    /// Renders the transcript rows `start_row..=end_row` offscreen and returns
    /// them as newline-joined text.
    pub(super) fn selection_text(&mut self, start_row: usize, end_row: usize) -> String {
        let width = self.scroll.transcript_area.width.saturating_sub(2) as usize;
        if width == 0 {
            return String::new();
        }
        self.transcript.ensure_memo(width);
        // The selection's rows are the scroll domain's: the boot chrome holds its
        // first rows, and they name no transcript row, so the yank reads the part
        // of the range that the plan covers.
        let Some(end_row) = self.scroll.plan_row(end_row) else {
            return String::new();
        };
        let start_row = self.scroll.plan_row(start_row).unwrap_or(0);
        let total_rows = self.transcript.total_visual_rows();
        if start_row >= total_rows {
            return String::new();
        }
        let end_row = end_row.min(total_rows.saturating_sub(1));
        let rows = end_row - start_row + 1;
        let buffer = self.paint_plan_rows(start_row, rows, width);
        let area = buffer.area;
        let mut text_rows: Vec<String> = Vec::with_capacity(rows);
        for y in 0..area.height {
            let mut text = String::new();
            for x in 0..area.width {
                if let Some(cell) = buffer.cell((x, y)) {
                    text.push(cell.symbol().chars().next().unwrap_or(' '));
                }
            }
            text_rows.push(text.trim_end().to_string());
        }
        text_rows.join("\n")
    }

    /// The text the mouse selection's cells hold, as displayed (Q9): every plan row
    /// the selection covers, cut to the columns it covers there and stripped of its
    /// trailing blank padding; a row that soft-wraps the one above it joins that row
    /// without a newline, and a newline separates the rows a source line opens.
    ///
    /// A covered row's head names no cell, so the payload opens on the row's first
    /// content column — the store's recorded head columns — and a row the selection
    /// covers only in its head contributes nothing.
    ///
    /// `None` when no selection is active or it covers no painted cell. The payload
    /// is read from the selection as it stands, so a frame that paints later cannot
    /// move it (Q11).
    pub(crate) fn cell_selection_text(&mut self) -> Option<String> {
        let selection = *self.scroll.cell_selection.as_ref()?;
        let width = self.scroll.transcript_area.width.saturating_sub(2) as usize;
        if width == 0 {
            return None;
        }
        self.transcript.ensure_memo(width);
        let (start, end) = selection.normalized_ends();
        let total_rows = self.transcript.total_visual_rows();
        if start.plan_row >= total_rows {
            return None;
        }
        let first_row = start.plan_row;
        let last_row = end.plan_row.min(total_rows.saturating_sub(1));
        let rows = last_row - first_row + 1;
        let wrapped = self.transcript.wrapped_rows(first_row, last_row);
        let buffer = self.paint_plan_rows(first_row, rows, width);
        let mut text = String::new();
        let mut started = false;
        for offset in 0..rows {
            let row = first_row + offset;
            let Some((mut column_start, column_end)) = selection.columns_on_row(row, width) else {
                continue;
            };
            if let Some(head) = self.transcript.row_head_columns(row) {
                column_start = column_start.max(head);
            }
            if column_start > column_end {
                continue;
            }
            let Some(cell_line) = self.row_text(&buffer, offset, column_start, column_end) else {
                continue;
            };
            let joins = wrapped.get(offset).copied().unwrap_or(false);
            if started {
                if !joins {
                    text.push('\n');
                }
            } else {
                started = true;
            }
            text.push_str(&cell_line);
        }
        (!text.is_empty()).then_some(text)
    }

    // region:    --- Support

    /// Paints plan rows `first_row..first_row + rows` at `width` into a fresh buffer
    /// through a cold row cache: the rows may sit anywhere in the transcript, and
    /// they must not evict the visible frame's canvases.
    fn paint_plan_rows(&mut self, first_row: usize, rows: usize, width: usize) -> Buffer {
        let area = Rect::new(
            0,
            0,
            width.min(u16::MAX as usize) as u16,
            rows.min(u16::MAX as usize) as u16,
        );
        let mut buffer = Buffer::empty(area);
        let window = PaintWindow {
            theme: &self.theme,
            width,
            first_row,
            height: rows,
            top: 0,
            now_millis: current_time_millis(),
        };
        self.transcript
            .paint_transcript_rows(&window, &mut RowCache::default(), &mut buffer);
        buffer
    }

    /// The cells `column_start..=column_end` of buffer row `row`, trimmed of their
    /// trailing blank padding; the leading cells stay as they are painted.
    fn row_text(
        &self,
        buffer: &Buffer,
        row: usize,
        column_start: usize,
        column_end: usize,
    ) -> Option<String> {
        let y = u16::try_from(row).ok()?;
        let mut text = String::new();
        for column in column_start..=column_end {
            let x = u16::try_from(column).ok()?;
            if let Some(cell) = buffer.cell((x, y)) {
                text.push(cell.symbol().chars().next().unwrap_or(' '));
            }
        }
        Some(text.trim_end().to_string())
    }

    // endregion: --- Support
}
