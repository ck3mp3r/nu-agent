//! The block's own goldens: the query line, the highlight, the one-row-per-line rule, and
//! the words a pool with no row at all says.

use agnt_render::catalog::picker::{
    AGENT_EMPTY_STATE, LEVEL_EMPTY_STATE, MODEL_EMPTY_STATE, SESSION_EMPTY_STATE, THEME_EMPTY_STATE,
};

use crate::tty_loop::paint::display_width;
use crate::tty_loop::selector::{SelectorKind, SelectorModel, SelectorOption};
use crate::tty_loop::view::view_selector;

use super::super::support::{NOW, WIDE, idle, paint};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the selector paints, THEN its query line and its rows are drawn with the highlight
/// on the chosen row.
#[test]
fn test_view_selector_marks_the_highlighted_row() -> Result<()> {
    // -- Setup & Fixtures
    let selector = SelectorModel::new(
        SelectorKind::Palette,
        vec![
            SelectorOption::row("alpha", "the first"),
            SelectorOption::row("beta", "the second"),
        ],
    );

    // -- Exec
    let block = view_selector(&selector, &idle(), WIDE, &paint(), NOW);

    // -- Check
    assert_eq!(block, "Query:\n❯ alpha  the first\n  beta  the second");
    Ok(())
}

/// WHEN the query grows past the paint width, THEN the query line stays one row, the rows
/// stay one per line at the fixed indent, and none of them reaches past the width: the block
/// cannot wrap, so no frame drifts.
#[test]
fn test_view_selector_keeps_one_row_per_line_at_any_query_length() -> Result<()> {
    // -- Setup & Fixtures
    let label = "a".repeat(60);
    let mut selector = SelectorModel::new(
        SelectorKind::Palette,
        vec![
            SelectorOption::row(&label, "the long one"),
            SelectorOption::row(format!("{label}b"), "the other"),
        ],
    );
    selector.set_query("a".repeat(40));
    // The query line is `Query: ` and the query, cut at the width: 30 cells leave 23 of the
    // query's 40 characters.
    let expected_query = format!("Query: {}", "a".repeat(23));

    // -- Exec
    let block = view_selector(&selector, &idle(), 30, &paint(), NOW);
    let lines: Vec<&str> = block.lines().collect();

    // -- Check
    assert_eq!(lines.len(), 3, "the query line and two rows: {block:?}");
    assert_eq!(lines[0], expected_query, "the query line is one row, cut");
    assert!(
        lines[1].starts_with("❯ a"),
        "the chosen row: {:?}",
        lines[1]
    );
    assert!(
        lines[2].starts_with("  a"),
        "the row after it: {:?}",
        lines[2]
    );
    for line in &lines {
        assert!(
            display_width(line) <= 30,
            "no row reaches past the paint width: {line:?}"
        );
    }
    Ok(())
}

/// WHEN the query leaves no row, THEN the block keeps its query line and says what the
/// picker says when there is nothing to pick: the line the user typed is still the surface's
/// answer, so the overlay must not vanish under it.
#[test]
fn test_view_selector_keeps_the_query_line_when_no_row_survives() -> Result<()> {
    // -- Setup & Fixtures
    let mut selector = SelectorModel::new(
        SelectorKind::Palette,
        vec![SelectorOption::row("alpha", "the first")],
    );
    selector.set_query("zzz");

    // -- Exec
    let block = view_selector(&selector, &idle(), WIDE, &paint(), NOW);

    // -- Check
    assert_eq!(block, "Query: zzz\nno rows");
    Ok(())
}

/// WHEN a picker's pool holds no row at all, THEN the block says so in that picker's own
/// words: a picker this mode has no data for is not a picker that never opened.
#[test]
fn test_view_selector_reports_an_empty_pool() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        (SelectorKind::Model, MODEL_EMPTY_STATE),
        (SelectorKind::ModelLevel, LEVEL_EMPTY_STATE),
        (SelectorKind::Agent, AGENT_EMPTY_STATE),
        (SelectorKind::Session, SESSION_EMPTY_STATE),
        (SelectorKind::Theme, THEME_EMPTY_STATE),
        (SelectorKind::Palette, "no rows"),
    ];

    // -- Exec & Check
    for (kind, message) in cases {
        let selector = SelectorModel::new(kind, Vec::new());
        let block = view_selector(&selector, &idle(), WIDE, &paint(), NOW);
        let mut expected = vec!["Query:".to_string()];
        expected.extend(kind.hint().map(str::to_string));
        expected.push(message.to_string());
        assert_eq!(block, expected.join("\n"), "{kind:?} says why it is empty");
    }
    Ok(())
}

/// WHEN the same table state paints twice, THEN the bytes are identical: no clock and no
/// terminal reaches the block beyond the reading the caller hands it.
#[test]
fn test_view_selector_paints_the_same_bytes_twice() -> Result<()> {
    // -- Setup & Fixtures
    let selector = SelectorModel::new(
        SelectorKind::Theme,
        vec![SelectorOption::cell("nord", "Nord")],
    );

    // -- Exec
    let first = view_selector(&selector, &idle(), WIDE, &paint(), NOW);
    let second = view_selector(&selector, &idle(), WIDE, &paint(), NOW);

    // -- Check
    assert_eq!(first, second, "the same state paints the same bytes");
    Ok(())
}
