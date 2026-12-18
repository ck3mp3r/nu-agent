//! The store's row view: the entry list and the frame plan the scroll math, the
//! paint, and a click resolve read.
//!
//! Split out of `mod.rs` for the file-size law. Every method here reads state the
//! store already maintains; none mutates it.

use agnt_render::planner::FramePlan;
use agnt_render::transcript::entry::TranscriptEntry;

use super::TranscriptStore;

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
