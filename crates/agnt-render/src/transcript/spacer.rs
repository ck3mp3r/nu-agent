//! The row a frame spends between two neighbours.
//!
//! A spacer is a row that exists because a rule said so. It has no word and no
//! record, and it belongs to the boundary between two entries rather than to
//! either one of them: it is a bare gap, and a component's own margin is rows of
//! its own, never a spacer.

use crate::catalog::RowHead;
use crate::transcript::ir::ContentLine;
use crate::transcript::render::RowIR;

// region:    --- Types

/// One spacer row.
///
/// A spacer stands on the pane's own background: no lane, no head, no surface,
/// and no word. The row carries what it stands on, so no encoder has to ask a
/// neighbour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Spacer;

// endregion: --- Types

// region:    --- Constructors

impl Spacer {
    /// A spacer on the pane's own background.
    pub(crate) const fn bare() -> Self {
        Self
    }
}

// endregion: --- Constructors

// region:    --- Accessors

impl Spacer {
    /// Its one row.
    pub(crate) fn row(&self) -> RowIR {
        RowIR {
            lane: None,
            head: RowHead::none(),
            line: ContentLine::empty(),
            wrapped: false,
        }
    }
}

// endregion: --- Accessors

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/spacer.rs"]
mod spacer_test;

// endregion: --- Tests
