//! The backend seams: the item seam, and one rect.

use crate::planner::PlannedItem;

use crate::theme::Theme;

// region:    --- Types

/// Where one entry lands in the frame: its first row, its width, and its row
/// count. Rows are absolute frame rows, so a backend never has to accumulate
/// offsets itself.
///
/// `rows` counts the entry's content plus the padding the planner keeps inside
/// this rect. `content_offset` is where the content starts: zero when the
/// entry is flush or its top padding is clipped at the frame edge.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RowRect {
    pub row: usize,
    pub width: usize,
    pub rows: usize,
    pub content_offset: usize,
}

impl RowRect {
    pub const fn new(row: usize, width: usize, rows: usize) -> Self {
        Self {
            row,
            width,
            rows,
            content_offset: 0,
        }
    }

    /// The first row past this rect.
    pub const fn end(&self) -> usize {
        self.row + self.rows
    }

    pub const fn is_empty(&self) -> bool {
        self.rows == 0
    }
}

/// One surface's encoder for a planned frame. One method, one planned item: the
/// plan carries the rows, so the backend receives rows rather than an item kind
/// and a new item kind adds no method and no arm here.
///
/// The backend owns presentation — theme, whether it may colour, SGR codes, cell
/// styles — while `agnt-render` owns the surfaces a row names, so the two can
/// never disagree about shape. Every consumer is generic over this trait
/// ([`crate::FramePlan::paint`]); no trait object is stored anywhere.
///
/// The trait is public because its first impls live outside this crate
/// ([`crate::PlainBackend`] here, the pane's and the drawer's encoders in their
/// own crates).
pub trait TranscriptBackend {
    /// Encode one planned item's rows, at its rect, into this backend's own
    /// output.
    fn paint_item(&mut self, planned: &PlannedItem, theme: &Theme);
}

// endregion: --- Types
