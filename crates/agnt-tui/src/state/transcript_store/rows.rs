//! The store's row view: the entry list and the frame plan the scroll math, the
//! paint, and a click resolve read.
//!
//! Split out of `mod.rs` for the file-size law. Every method here reads state the
//! store already maintains; none mutates it.

use agnt_render::planner::FramePlan;
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::render::{FamilyRender, RowContext};

use super::TranscriptStore;
use crate::state::selection::RowCells;

// region:    --- TranscriptStore

impl TranscriptStore {
    /// Total visual rows across all entries at the indexed width: the frame
    /// plan's own height.
    pub(crate) fn total_visual_rows(&self) -> usize {
        self.frame_plan.total_rows
    }

    /// The entry whose rows cover visual row `visual`, if any.
    ///
    /// The walk reads the plan the pane paints from: the first block that starts at
    /// or above `visual` decides, and a row between two entries belongs to the one
    /// below it — the spacer rows sit inside its span, exactly as they did when the
    /// entry carried them.
    pub(crate) fn entry_at_visual_row(&self, visual: usize) -> Option<usize> {
        self.memo_width?;
        if visual >= self.frame_plan.total_rows {
            return None;
        }
        let items = &self.frame_plan.items;
        let position = items
            .partition_point(|item| item.rect.row <= visual)
            .checked_sub(1)?;
        items
            .get(position..)?
            .iter()
            .find(|item| item.entry.is_some())
            .map(|item| item.index)
    }

    /// The frame plan the paint walks, the scroll math measures and a click
    /// resolves against: one block per entry, and one per spacer the manager's
    /// rules owe, at the rows the frame paints.
    pub(crate) fn frame_plan(&self) -> &FramePlan {
        &self.frame_plan
    }

    /// The cells of plan row `row`, laid out in terminal columns as the pane paints
    /// them: the row's lane head, its spans and the blank columns to the right
    /// edge. A spacer row paints no word, so its cells are blank.
    ///
    /// `None` for a row the plan does not cover, and for a store that has not
    /// measured at a width yet: with no plan there is no row to name.
    pub(crate) fn row_cells(&self, row: usize) -> Option<RowCells> {
        let width = self.memo_width?;
        let item = self
            .frame_plan
            .items
            .iter()
            .find(|item| row >= item.rect.row && row < item.rect.end())?;
        if item.entry.is_none() {
            return Some(RowCells::blank(width));
        }
        let entry = self.entries.get(item.index)?;
        // The rows are the ones the memo measured this entry with: the same family
        // stream, at the same width and rail state, with the frame clock's value
        // the measure reads.
        let rows = entry.rows(&RowContext::new(
            width,
            self.is_reasoning_expanded(item.index),
            0,
        ));
        Some(RowCells::from_row(rows.get(row - item.rect.row)?, width))
    }

    /// The columns plan row `row`'s head reserves ahead of its content: the lane's
    /// gutter and status cell as the measure walk recorded them.
    ///
    /// `None` for a row the plan does not cover, and for a store that has not
    /// measured at a width yet. A spacer row paints no head, so it answers `0`.
    ///
    /// The answer reads the plan item's block and one memo slot, so the read
    /// projects no entry — [`Self::row_cells`] re-projects the whole entry per call.
    pub(crate) fn row_head_columns(&self, row: usize) -> Option<usize> {
        self.memo_width?;
        let item = self
            .frame_plan
            .items
            .iter()
            .find(|item| row >= item.rect.row && row < item.rect.end())?;
        if item.entry.is_none() {
            return Some(0);
        }
        let offset = row - item.rect.row;
        self.memo.head_columns.get(item.index)?.get(offset).copied()
    }

    /// Whether each plan row in `start..=end` soft-wraps the row above it: the same
    /// content line, broken at the wrap budget. One entry projection per block the
    /// range covers, never one per row; a spacer row and a row the plan does not
    /// cover carry `false`.
    pub(crate) fn wrapped_rows(&self, start: usize, end: usize) -> Vec<bool> {
        if start > end {
            return Vec::new();
        }
        let mut wrapped = vec![false; end - start + 1];
        let Some(width) = self.memo_width else {
            return wrapped;
        };
        for item in &self.frame_plan.items {
            if item.entry.is_none() {
                continue;
            }
            let from = item.rect.row.max(start);
            let to = item.rect.end().saturating_sub(1).min(end);
            if from > to {
                continue;
            }
            let Some(entry) = self.entries.get(item.index) else {
                continue;
            };
            let rows = entry.rows(&RowContext::new(
                width,
                self.is_reasoning_expanded(item.index),
                0,
            ));
            for row in from..=to {
                let offset = row - item.rect.row;
                if let Some(row_ir) = rows.get(offset)
                    && let Some(slot) = wrapped.get_mut(row - start)
                {
                    *slot = row_ir.wrapped;
                }
            }
        }
        wrapped
    }

    // region:    --- Accessors

    pub(crate) fn entries(&self) -> &[TranscriptEntry] {
        &self.entries
    }

    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    // endregion: --- Accessors
}

// endregion: --- TranscriptStore
