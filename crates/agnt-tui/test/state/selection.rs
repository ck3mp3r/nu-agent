//! Tests for the transcript selection models: the keyboard's row selection, the
//! mouse's cell-anchored selection, the row-cell geometry a pointer resolves
//! against, and the eviction that clears it.
//!
//! The suite is split into topical sub-files; each pulls the shared imports in
//! with `use super::*;`.

use super::selection::{
    CellAnchor, CellHit, CellSelection, CellUnit, RowCells, TranscriptSelection,
};

// region:    --- Modules

#[path = "selection/cells.rs"]
mod cells;

#[path = "selection/eviction.rs"]
mod eviction;

#[path = "selection/hit_test.rs"]
mod hit_test;

// endregion: --- Modules

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn transcript_selection_tracks_anchor_cursor_and_normalized_range() {
    // -- Setup & Fixtures: selections anchored at the top and at the bottom.
    let cases = [(0usize, (0usize, 0usize)), (42, (42, 42))];

    // -- Exec & Check
    for (index, expected_range) in cases {
        let selection = TranscriptSelection::new(index);
        assert_eq!(selection.anchor(), index);
        assert_eq!(selection.cursor(), index);
        assert_eq!(selection.normalized_range(), expected_range);
    }

    // -- Setup & Fixtures: a cursor moved above the anchor.
    let mut selection = TranscriptSelection::new(7);

    // -- Exec
    selection.set_cursor(2);

    // -- Check
    assert_eq!(selection.anchor(), 7);
    assert_eq!(selection.cursor(), 2);
    assert_eq!(selection.normalized_range(), (2, 7));
}
