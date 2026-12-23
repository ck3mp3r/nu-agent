//! The scroll domain's viewport geometry: what the last render placed, which
//! terminal point names which transcript cell, and the metrics the renderer reports
//! back so the scroll math and the paint cannot drift.

use super::super::selection::CellHit;
use super::super::transcript_store::TranscriptStore;
use super::ScrollState;
use ratatui::layout::Position;

// region:    --- Render sync

impl ScrollState {
    /// Applies the viewport metrics computed by the transcript renderer during
    /// the current frame: the scrollable surface's total rows, derived max scroll,
    /// and the tail-follow cursor pin (the cursor rides the last visual row while
    /// following the tail). Returns the clamped max scroll offset for the
    /// renderer's effective-offset computation.
    ///
    /// The total is the scrollable surface's: the pane's boot chrome rows and the
    /// plan's rows together, because the offset measures both.
    pub fn sync_after_render(&mut self, total_visual_rows: usize) -> usize {
        self.total_visual_rows = total_visual_rows;
        let max_scroll = total_visual_rows.saturating_sub(self.viewport_height);
        self.max_scroll = max_scroll;
        if self.following_tail {
            let pinned_row = total_visual_rows.saturating_sub(1);
            self.cursor_visual_row = pinned_row;
            if let Some(sel) = &mut self.selection {
                sel.set_cursor(pinned_row);
            }
        }
        max_scroll
    }
}

// endregion: --- Render sync

// region:    --- Geometry

impl ScrollState {
    /// Whether a terminal cell coordinate falls inside the transcript pane as
    /// laid out by the last render. Before the first render the stored area is
    /// empty, so every point is outside.
    pub fn contains_transcript_point(&self, column: u16, row: u16) -> bool {
        self.transcript_area.contains(Position::new(column, row))
    }

    /// The transcript row a frame row covers, as the last render placed it.
    ///
    /// `None` for a row outside the pane or for one of the boot chrome's rows: the
    /// chrome is the scrollable surface's first rows and names no transcript entry.
    pub(crate) fn transcript_visual_row(&self, row: u16) -> Option<usize> {
        let top = self.transcript_area.y;
        if row < top || row >= self.transcript_area.bottom() {
            return None;
        }
        self.plan_row(self.scroll_offset + usize::from(row - top))
    }

    /// The transcript row a scroll-domain row names, when that row is one of the
    /// transcript's.
    ///
    /// The boot chrome holds the scroll domain's first rows and the store's rows
    /// start after them, so every read the store answers translates here.
    pub(crate) fn plan_row(&self, joint_row: usize) -> Option<usize> {
        joint_row.checked_sub(self.chrome_rows)
    }

    /// The transcript cell a terminal point names, as the last render placed it:
    /// the entry the cell belongs to, the plan row, and the cell column. A column
    /// on a wide grapheme's covered cell names the grapheme's anchor column, and a
    /// column right of the row's last cell clamps to it.
    ///
    /// `None` for a point outside the pane and for one of the boot chrome's rows:
    /// the chrome names no transcript entry.
    pub(crate) fn hit_test(
        &self,
        store: &TranscriptStore,
        column: u16,
        row: u16,
    ) -> Option<CellHit> {
        if !self.contains_transcript_point(column, row) {
            return None;
        }
        let plan_row = self.transcript_visual_row(row)?;
        let entry = store.entry_at_visual_row(plan_row)?;
        let entry_id = store.entry_version(entry)?.id;
        let cells = store.row_cells(plan_row)?;
        let column = cells.anchor_column(usize::from(column - self.transcript_area.x));
        Some(CellHit::new(entry, entry_id, plan_row, column, cells))
    }
}

// endregion: --- Geometry
