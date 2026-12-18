//! The live tail: the half of a frame a later record can still change.
//!
//! A surface that scrolls its rows instead of repainting a viewport paints a turn
//! as it happens: the finished prefix is printed once, and the tail is kept live
//! and replaced at each arrival. The tail travels as the frame plan's own blocks —
//! an entry's block, and the boundary block the rules owe between two of them — so
//! the live half carries the plan's spacing and re-shapes no slice of its own.

use agnt_render::Theme;
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::render::RowIR;

use crate::renderer::entries::encode_row;

// region:    --- Types

/// One frame at one moment, split where the frame stops being final.
///
/// The split is what lets a surface that scrolls its rows — instead of
/// repainting a viewport — paint a turn as it happens: the finished prefix is
/// appended to the scrollback once, and the open tail is the plan's blocks the
/// turn still owns, which the surface keeps live and replaces at each arrival.
/// Both halves are the same frame, in fold order: one plan, indexed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StreamedRows {
    /// Rows no later record can change, in frame order.
    pub(crate) finished: Vec<String>,
    /// The plan's blocks the turn still owns, in frame order.
    pub(crate) open: Vec<TailEntry>,
}

/// One block of the live tail: the entry it belongs to, or the boundary the rules
/// placed between two entries.
///
/// The rows are the frame plan's, so the tail carries the same spacing a settled
/// frame does. A surface that opens a rail re-shapes that one entry's block and no
/// other: the boundary blocks around it are the rules' and never change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TailEntry {
    /// The fold index of the entry this block belongs to, or — for a boundary
    /// block — the index of the entry the rules owe those rows after.
    pub(crate) index: usize,
    /// The entry this block draws, or `None` for a boundary block.
    pub(crate) entry: Option<TranscriptEntry>,
    /// The rows the frame plan shaped for this block.
    pub(crate) rows: Vec<RowIR>,
}

// endregion: --- Types

// region:    --- Impls

impl StreamedRows {
    /// Whether the answer carries no row at all.
    pub fn is_empty(&self) -> bool {
        self.finished.is_empty() && self.open.is_empty()
    }
}

// endregion: --- Impls

// region:    --- Functions

/// The rows a live tail draws at `columns`: the blocks the frame plan placed, in
/// frame order, encoded for this surface.
///
/// The spacing is the plan's — the boundary blocks travel beside the entries — so
/// a live composition is the settled frame's own rows, never a second derivation.
pub(crate) fn live_rows(
    tail: &[TailEntry],
    columns: usize,
    use_color: bool,
    theme: &Theme,
) -> Vec<String> {
    let width = columns.max(1);
    tail.iter()
        .flat_map(|block| &block.rows)
        .map(|row| encode_row(row, width, use_color, theme))
        .collect()
}

// endregion: --- Functions
