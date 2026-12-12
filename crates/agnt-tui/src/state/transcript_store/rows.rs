//! The store's row view: the entry list and the height-index reads the frame,
//! the scroll math, and a click resolve against.
//!
//! Split out of `mod.rs` for the file-size law. Every method here reads state the
//! store already maintains; none mutates it.

use agnt_render::backend::RowRect;
use agnt_render::planner::{FramePlan, LayoutPlanner, PlannedEntry};
use agnt_render::transcript::entry::TranscriptEntry;

use super::TranscriptStore;

// region:    --- TranscriptStore

impl TranscriptStore {
    /// Cumulative start row of entry `index` in the height index. The row
    /// includes the separator rows the entry's own span carries.
    pub(crate) fn start_row_of(&self, index: usize) -> usize {
        self.height_index.starts.get(index).copied().unwrap_or(0)
    }

    /// Total visual rows across all entries at the indexed width.
    pub(crate) fn total_visual_rows(&self) -> usize {
        self.height_index.total_rows
    }

    /// Entry index range covering visual rows `offset..offset + viewport`
    /// (exclusive end), via binary search over the height index.
    pub(crate) fn visible_window(&self, offset: usize, viewport: usize) -> (usize, usize) {
        self.height_index.visible_window(offset, viewport)
    }

    /// The entry whose rows cover visual row `visual`, if any.
    ///
    /// The walk reads the same height index the frame paints from, so a click
    /// resolves to exactly the entry the reader pointed at — including a rail the
    /// user already opened, whose text rows belong to it.
    pub(crate) fn entry_at_visual_row(&self, visual: usize) -> Option<usize> {
        self.height_index_width?;
        let index = self
            .height_index
            .starts
            .partition_point(|&start| start <= visual)
            .checked_sub(1)?;
        let entry = self.height_index.entries.get(index)?;
        let end = self
            .height_index
            .starts
            .get(index)?
            .saturating_add(entry.rows);
        (visual < end).then_some(index)
    }

    /// The frame plan for entries `first..last`: each entry's family, the gap
    /// rows before it, and its absolute row rect, from the cached
    /// measurements. `total_rows` is the whole transcript's row count — every
    /// rect is an absolute frame row, so a window's plan and the scroll math
    /// cannot disagree.
    pub(crate) fn frame_plan(&self, first: usize, last: usize, width: usize) -> FramePlan {
        let end = last.min(self.entries.len());
        let start = first.min(end);
        let mut planned = Vec::with_capacity(end - start);
        for index in start..end {
            let Some(height) = self.height_index.entries.get(index) else {
                break;
            };
            let Some(metrics) = self.height_index.metrics.get(index) else {
                break;
            };
            planned.push(PlannedEntry {
                index,
                family: metrics.family,
                gap_before: height.gap,
                rect: RowRect::new(
                    self.start_row_of(index) + height.gap,
                    width,
                    height.rows.saturating_sub(height.gap),
                )
                .with_content_offset(height.padding_top),
            });
        }
        let trailing_gap = if end == self.entries.len() {
            self.height_index
                .metrics
                .last()
                .map_or(0, |metrics| LayoutPlanner::trailing_gap(metrics.family))
        } else {
            0
        };
        FramePlan {
            entries: planned,
            trailing_gap,
            total_rows: self.height_index.total_rows,
        }
    }

    // region:    --- Accessors

    pub(crate) fn entries(&self) -> &[TranscriptEntry] {
        &self.entries
    }

    pub(crate) fn entries_mut(&mut self) -> &mut [TranscriptEntry] {
        &mut self.entries
    }

    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    // endregion: --- Accessors
}

// endregion: --- TranscriptStore
