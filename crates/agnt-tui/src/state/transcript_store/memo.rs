//! The measure memo: one measured row count and the per-row head columns per
//! entry, and the frame plan built from it.
//!
//! The memo is the only thing the surface caches. It answers one entry's content
//! rows at the measured width, and the frame plan asks it for those rows instead of
//! projecting the entry again. It also records the columns each measured row's head
//! reserves ahead of its content, read in the same walk. It holds no position:
//! every rect and the frame's total belong to the plan that was built from it
//! ([`MeasureMemo::plan`]).
//!
//! The store keeps the memo in lockstep with its entries: a push measures nothing
//! and hands the entry to the frame, an in-place mutation measures the entry it
//! touches, and a width change re-measures the whole list. Nothing here knows about
//! pushes or cursors.

use agnt_render::planner::{FramePlan, LayoutPlanner};
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::render::{FamilyRender, RowContext, RowIR};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

// region:    --- Types

/// The per-entry measure memo at the measured width, parallel to the entry list:
/// the row count the frame plan asks each entry for, and the columns each row's
/// head reserves ahead of its content.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::state) struct MeasureMemo {
    /// The row count the frame plan asks each entry for, by entry index.
    pub(super) metrics: Vec<usize>,
    /// Each measured row's head columns, by entry index and row offset within
    /// that entry's block.
    pub(in crate::state) head_columns: Vec<Vec<usize>>,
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
        let mut metrics = Vec::with_capacity(entries.len());
        let mut head_columns = Vec::with_capacity(entries.len());
        for (position, entry) in entries.iter().enumerate() {
            let columns = Self::measure(
                entry,
                width,
                expanded.get(position).copied().unwrap_or(false),
            );
            metrics.push(columns.len());
            head_columns.push(columns);
        }
        Self {
            metrics,
            head_columns,
        }
    }

    /// Measure one entry's rows at `width`, answering each row's head columns in
    /// the same walk.
    ///
    /// `expanded` is the surface's selection state for this entry: a rail the user
    /// opened measures taller than its one-liner, which is what makes the
    /// transcript re-flow in place.
    pub(super) fn measure(entry: &TranscriptEntry, width: usize, expanded: bool) -> Vec<usize> {
        let rows = entry.rows(&RowContext::new(width, expanded, 0));
        if width == 0 {
            return vec![0; rows.len()];
        }
        let mut buffer =
            Buffer::empty(Rect::new(0, 0, u16::try_from(width).unwrap_or(u16::MAX), 1));
        rows.iter()
            .map(|row| head_columns(row, &mut buffer))
            .collect()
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

// region:    --- Support

/// The columns one row's head reserves ahead of its content: the gutter and the
/// status cell written through the pane's own encoder, the same
/// `Buffer::set_stringn` write `RowCells::from_row` makes, clipped at the row's
/// right edge.
fn head_columns(row: &RowIR, buffer: &mut Buffer) -> usize {
    let mut column = 0;
    for text in [row.head.gutter(), row.head.leading()] {
        let Ok(x) = u16::try_from(column) else {
            return column;
        };
        let (next, _) = buffer.set_stringn(x, 0, &text, usize::MAX, Style::default());
        column = usize::from(next);
    }
    column
}

// endregion: --- Support
