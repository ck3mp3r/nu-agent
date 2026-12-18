//! The footer's wrap, pinned: one row while both ends fit, the left end at the full
//! width with the right end right-aligned under it when they do not — and the right end
//! never dropped.

use crate::tty_loop::paint::display_width;
use crate::tty_loop::view::view_status;

use super::support::{WIDE, footer_status, paint, right_aligned};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN both ends fit at the width, THEN one row paints: the left end, the padding, the
/// right end at the row's edge.
#[test]
fn test_view_status_paints_one_row_while_both_ends_fit() -> Result<()> {
    // -- Setup & Fixtures
    let status = footer_status();

    // -- Exec
    let rows = view_status(&status, None, WIDE, &paint());

    // -- Check
    assert_eq!(rows.len(), 1, "both ends on one row: {rows:?}");
    assert!(
        rows[0].ends_with("\u{e725} main ┃ ~/proj"),
        "the right end closes the row: {:?}",
        rows[0]
    );
    Ok(())
}

/// WHEN the left end's full-width bytes plus the right end exceed the width, THEN the
/// left paints alone and the right end rides the row under it, right-aligned.
#[test]
fn test_view_status_wraps_the_right_end_under_the_left() -> Result<()> {
    // -- Setup & Fixtures
    let status = footer_status();
    let left = "○ reviewer ┃ anthropic/x ┃ 1.2k (12%) · 40 thinking · $0.012";
    let ends = "\u{e725} main ┃ ~/proj";

    // -- Exec
    let rows = view_status(&status, None, 75, &paint());

    // -- Check
    assert_eq!(rows.len(), 2, "the right end takes the row under: {rows:?}");
    assert_eq!(rows[0], left, "the left keeps the whole width");
    assert_eq!(
        rows[1],
        right_aligned(ends, 75),
        "the right end stands at the pane's edge"
    );
    Ok(())
}

/// WHEN the left end is itself cut, THEN the right end still paints on its own row: the
/// wrap costs the left nothing, and the branch and the path are never dropped for want of
/// room beside the identity pair.
#[test]
fn test_view_status_keeps_the_right_end_when_the_left_is_cut() -> Result<()> {
    // -- Setup & Fixtures
    let status = footer_status();

    // -- Exec
    let rows = view_status(&status, None, 40, &paint());
    let under = rows.get(1).ok_or("the wrapped right end")?;

    // -- Check
    assert_eq!(rows.len(), 2, "one row per end: {rows:?}");
    assert_eq!(display_width(under), 40, "right-aligned at the width");
    assert!(
        under.ends_with("\u{e725} main ┃ ~/proj"),
        "the branch and the path survive: {under:?}"
    );
    Ok(())
}

/// WHEN even the right end alone is wider than the width, THEN its own row is cut at the
/// width from the front, so the tail — the path a session works in — is what survives.
#[test]
fn test_view_status_cuts_an_oversized_right_end_from_its_front() -> Result<()> {
    // -- Setup & Fixtures
    let status = footer_status();

    // -- Exec
    let rows = view_status(&status, None, 12, &paint());

    // -- Check
    assert_eq!(rows.len(), 2, "the right end still has its row: {rows:?}");
    assert_eq!(
        rows[1], "ain ┃ ~/proj",
        "the cut keeps the end the row reads from"
    );
    assert_eq!(display_width(&rows[1]), 12, "cut at the width");
    Ok(())
}

/// WHEN the same facts render at the same width twice, THEN the rows are identical: the
/// wrap is a function of the facts and the width, never of the moment.
#[test]
fn test_view_status_paints_the_same_rows_twice() -> Result<()> {
    // -- Setup & Fixtures
    let status = footer_status();

    // -- Exec
    let first = view_status(&status, None, 50, &paint());
    let second = view_status(&status, None, 50, &paint());

    // -- Check
    assert_eq!(first, second, "the same facts paint the same rows");
    Ok(())
}
