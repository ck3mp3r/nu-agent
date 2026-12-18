//! The shared pane margin: the width a pane keeps at its edges, and where the
//! margin folds.

use super::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN a pane is at or over the floor, THEN every block SHALL be inset by the
/// shared margin on both edges.
#[test]
fn test_layout_pane_side_margin_keeps_the_shared_margin_at_the_floor() -> Result<()> {
    // -- Setup & Fixtures
    let columns = [PANE_SIDE_MARGIN_FLOOR, 24, 120];

    // -- Exec & Check
    for columns in columns {
        assert_eq!(
            pane_side_margin(columns),
            PANE_SIDE_MARGIN,
            "a {columns}-column pane keeps the shared margin"
        );
        assert_eq!(
            pane_columns(columns),
            columns - 2 * PANE_SIDE_MARGIN,
            "a {columns}-column pane gives its content the inset width"
        );
    }
    Ok(())
}

/// WHEN a pane is narrower than the floor, THEN the margin SHALL fold and the
/// pane SHALL keep every content cell.
#[test]
fn test_layout_pane_side_margin_folds_under_the_floor() -> Result<()> {
    // -- Setup & Fixtures
    let columns = [0, 1, PANE_SIDE_MARGIN_FLOOR - 1];

    // -- Exec & Check
    for columns in columns {
        assert_eq!(
            pane_side_margin(columns),
            0,
            "a {columns}-column pane has no column to give"
        );
        assert_eq!(
            pane_columns(columns),
            columns,
            "a {columns}-column pane keeps its content cells"
        );
    }
    Ok(())
}
