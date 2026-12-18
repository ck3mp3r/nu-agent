//! The entry families' rows as this surface writes them.
//!
//! The rows come from the shared family stream: every family emits its head, its
//! wrap and its spacers once, in `agnt_render`, and this module turns each row
//! into the bytes a terminal prints. No family shape lives here — no wrap budget,
//! no margin, no glyph — so the pane and the drawer cannot drift on one that is
//! written down in both.

// region:    --- Support

use agnt_render::Theme;
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::render::{FamilyRender, RowContext, RowIR};

use crate::view::{RowInk, TtyView};

/// One row of the shared stream as this surface writes it: the head's cells, the
/// row's spans, and the cells past them, each group over the row's background.
///
/// The drawer's encoder, as the pane's is its own: both walk the family stream's
/// rows, so a row one surface writes is a row the other writes.
pub(crate) fn encode_row(row: &RowIR, width: usize, use_color: bool, theme: &Theme) -> String {
    row.line
        .styled_row(&row.head, width, use_color, theme, row.base_ink(theme))
}

// endregion: --- Support

// region:    --- TtyView

impl TtyView for TranscriptEntry {
    fn rows(&self, width: usize, expanded: bool, ink: &RowInk<'_>) -> Vec<String> {
        <Self as FamilyRender>::rows(self, &RowContext::new(width, expanded, ink.now_millis))
            .iter()
            .map(|row| encode_row(row, width, ink.use_color, ink.theme))
            .collect()
    }
}

// endregion: --- TtyView

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/renderer/entries/test.rs"]
mod test;

// endregion: --- Tests
