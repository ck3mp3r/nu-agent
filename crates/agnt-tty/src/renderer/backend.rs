//! The ANSI backend: the render layer's terminal backend over the planned rows.
//!
//! The plan carries every row of the frame — a family's rows, a boundary's spacer
//! rows — so this backend encodes them and derives none: no gap count, no
//! remembered neighbour, no measured height. The content itself is the data level's
//! projection — the same functions the plain backend consumes — so the surfaces
//! carry the same rows and differ only in styling. The cross-surface golden test
//! pins that agreement.

use agnt_kernel::ToolStatus;
use agnt_render::catalog::{LaneKind, LaneLine};
use agnt_render::transcript::renderer::ItemStatus;
use agnt_render::{PlannedItem, Theme, TranscriptBackend};

use crate::view::TtyView;

// region:    --- Types

/// The ANSI backend's output: one decorated row per visual row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TtyBackend {
    lines: Vec<String>,
    use_color: bool,
}

// endregion: --- Types

// region:    --- Constructors

impl TtyBackend {
    /// A backend that emits ANSI escapes only when `use_color` is true.
    pub fn new(use_color: bool) -> Self {
        Self {
            lines: Vec::new(),
            use_color,
        }
    }
}

// endregion: --- Constructors

// region:    --- Accessors

impl TtyBackend {
    /// Take the painted rows out of the backend.
    ///
    /// A frame is painted in one pass and read once, so the rows leave with the
    /// backend that painted them: no caller needs a second copy while it lives.
    pub fn into_rows(self) -> Vec<String> {
        self.lines
    }
}

// endregion: --- Accessors

// region:    --- TranscriptBackend

impl TranscriptBackend for TtyBackend {
    /// Append one planned item's rows as ANSI text, in paint order.
    ///
    /// The plan carries every row of the frame — entries and boundary spacers
    /// alike — so the drawer appends them and derives no row of its own: no gap
    /// count, no remembered neighbour, no measured height.
    fn paint_item(&mut self, planned: &PlannedItem, theme: &Theme) {
        for row in &planned.rows {
            self.lines.push(super::entries::encode_row(
                row,
                planned.rect.width,
                self.use_color,
                theme,
            ));
        }
    }
}

// endregion: --- TranscriptBackend

// region:    --- Drawer

/// The glyph a settled call's disposition draws: the shared indicator
/// vocabulary, so a live row and an entry-model row draw the same glyph.
///
/// The mapping is the render layer's ([`ItemStatus::of_tool`]), so the drawer and
/// the record fold cannot settle one call into two glyphs.
impl TtyView for ToolStatus {
    fn status(&self) -> ItemStatus {
        ItemStatus::of_tool(*self)
    }
}

// endregion: --- Drawer

// region:    --- Support

/// The gutter a streamed answer's block opens with: the assistant lane's own
/// head, so a live block carries the column the settled row will take.
pub(crate) fn assistant_head() -> String {
    LaneLine::new(LaneKind::Assistant)
        .head(None, false)
        .gutter()
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/renderer/backend.rs"]
mod backend_test;

#[cfg(test)]
#[path = "../../test/renderer/backend_bands.rs"]
mod backend_bands_test;

#[cfg(test)]
#[path = "../../test/renderer/backend_prefix.rs"]
mod backend_prefix_test;

#[cfg(test)]
#[path = "../../test/renderer/bg.rs"]
mod bg_test;

#[cfg(test)]
#[path = "../../test/renderer/bg_margins.rs"]
mod bg_margins_test;

#[cfg(test)]
#[path = "../../test/renderer/bg_rows.rs"]
mod bg_rows_test;

#[cfg(test)]
#[path = "../../test/renderer/golden.rs"]
mod golden_test;

#[cfg(test)]
#[path = "../../test/renderer/parity.rs"]
mod parity_test;

#[cfg(test)]
#[path = "../../test/renderer/support.rs"]
pub(crate) mod support;

// endregion: --- Tests
