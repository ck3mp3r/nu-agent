//! The pane's side margin: the one inset every surface keeps on the chrome it draws.
//!
//! The value is shared, the application is not: each surface decides which of its
//! blocks the margin belongs to and how a block spends the columns between them.
//! Sharing the value is what keeps the two surfaces from drifting apart at the
//! pane's edges.

// region:    --- Types

/// The columns a surface keeps clear at each side of the pane it draws.
///
/// The number is private to this module: a surface reads it through the two functions
/// below, which are the one place the floor is applied.
const PANE_SIDE_MARGIN: u16 = 1;

/// The narrowest pane that keeps [`PANE_SIDE_MARGIN`].
///
/// A pane under this width has no column to give: it keeps its content cells and
/// folds the margin, so the block it draws still fits the terminal.
const PANE_SIDE_MARGIN_FLOOR: u16 = 8;

// endregion: --- Types

// region:    --- Functions

/// The margin a pane `columns` wide keeps at each side: `PANE_SIDE_MARGIN` while
/// the pane has room for it, and nothing when it does not.
pub const fn pane_side_margin(columns: u16) -> u16 {
    if columns >= PANE_SIDE_MARGIN_FLOOR {
        PANE_SIDE_MARGIN
    } else {
        0
    }
}

/// The columns a pane `columns` wide gives its content: the pane less its side
/// margin on both edges.
pub const fn pane_columns(columns: u16) -> u16 {
    columns.saturating_sub(2 * pane_side_margin(columns))
}

// endregion: --- Functions

// region:    --- Tests

#[cfg(test)]
#[path = "../test/layout.rs"]
mod layout_test;

// endregion: --- Tests
