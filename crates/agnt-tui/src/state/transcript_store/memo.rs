//! The measure memo: one measured row count per entry, and the frame plan built
//! from it.
//!
//! The memo is the only thing the surface caches. It answers one entry's content
//! rows at the measured width, and the frame plan asks it for those rows instead of
//! projecting the entry again. It holds no position: every rect and the frame's
//! total belong to the plan that was built from it ([`MeasureMemo::plan`]).
//!
//! The store keeps the memo in lockstep with its entries: a push measures nothing
//! and hands the entry to the frame, an in-place mutation measures the entry it
//! touches, and a width change re-measures the whole list. Nothing here knows about
//! pushes or cursors.

use agnt_render::planner::{FramePlan, LayoutPlanner};
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::render::{FamilyRender, RowContext};

// region:    --- Types

/// The per-entry row-count memo at the measured width, parallel to the entry list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct MeasureMemo {
    /// The row count the frame plan asks each entry for, by entry index.
    pub(super) metrics: Vec<usize>,
}

// endregion: --- Types

// region:    --- MeasureMemo

impl MeasureMemo {
    /// Wholesale re-measure of every entry at `width`.
    ///
    /// Measurement walks the same family row stream the paint does, so a measured
    /// row count and a painted row count cannot drift apart — and the stream reads
    /// no theme data by construction, so any theme yields the same row count.
    pub(super) fn rebuild(entries: &[TranscriptEntry], width: usize, expanded: &[bool]) -> Self {
        let metrics = entries
            .iter()
            .enumerate()
            .map(|(position, entry)| {
                Self::measure(
                    entry,
                    width,
                    expanded.get(position).copied().unwrap_or(false),
                )
            })
            .collect();
        Self { metrics }
    }

    /// Measure one entry's rows at `width`.
    ///
    /// `expanded` is the surface's selection state for this entry: a rail the user
    /// opened measures taller than its one-liner, which is what makes the
    /// transcript re-flow in place.
    pub(super) fn measure(entry: &TranscriptEntry, width: usize, expanded: bool) -> usize {
        entry.rows(&RowContext::new(width, expanded, 0)).len()
    }

    /// Build the frame plan from the memo.
    ///
    /// The plan is the frame's only geometry: every rect and the frame's total rows
    /// are the planner's, with the manager's spacer rules between neighbours and
    /// after the last one. This walk only reads the memo, so no entry is projected
    /// and no position is invented.
    pub(super) fn plan(&self, entries: &[TranscriptEntry], width: usize) -> FramePlan {
        LayoutPlanner::plan_heights(entries, width, |index| self.content_rows(index))
    }

    /// The memo's answer for entry `index`, or zero for an entry the frame has not
    /// measured yet.
    pub(super) fn content_rows(&self, index: usize) -> usize {
        self.metrics.get(index).copied().unwrap_or(0)
    }
}

// endregion: --- MeasureMemo
