//! The persona table's goldens: `Agent | Description | A`, the active mark, and the
//! name-and-sentence footer.

use crate::tty_loop::selector::{SelectorKind, SelectorModel};
use crate::tty_loop::status::LoopStatus;
use crate::tty_loop::view::view_selector;

use super::super::support::{NOW, WIDE, idle, paint};
use super::support::{agent_header, agent_option, agent_row};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the persona pool paints, THEN the block is the TUI's table as text: the column
/// names over the cells, every row carrying its name and its description, the `*` in the
/// A cell of the persona the session runs as, and the selected row's name and sentence on
/// the footer row.
#[test]
fn test_view_selector_paints_the_agent_table() -> Result<()> {
    // -- Setup & Fixtures
    let selector = SelectorModel::new(
        SelectorKind::Agent,
        vec![
            agent_option("reviewer", Some("reads a diff and says no")),
            agent_option("scribe", None),
        ],
    );
    let status = LoopStatus::new("anthropic/x", Some("reviewer".to_string()));

    // -- Exec
    let block = view_selector(&selector, &status, WIDE, &paint(), NOW);

    // -- Check
    let expected = [
        "Query:".to_string(),
        agent_header(),
        format!(
            "❯ {}",
            agent_row("reviewer", "reads a diff and says no", "*")
        ),
        "  scribe".to_string(),
        "  reviewer — reads a diff and says no".to_string(),
    ]
    .join("\n");
    assert_eq!(block, expected);
    Ok(())
}

/// WHEN the session runs no persona, THEN no row carries the mark: the `*` is the loop's
/// fact, not the catalog's, and the footer still names the selected row.
#[test]
fn test_view_selector_marks_the_active_agent_only_when_one_runs() -> Result<()> {
    // -- Setup & Fixtures
    let selector = SelectorModel::new(
        SelectorKind::Agent,
        vec![agent_option("reviewer", Some("reads a diff and says no"))],
    );

    // -- Exec
    let block = view_selector(&selector, &idle(), WIDE, &paint(), NOW);

    // -- Check
    assert!(!block.contains('*'), "no persona runs: {block:?}");
    assert_eq!(
        block.lines().last(),
        Some("  reviewer — reads a diff and says no"),
        "the footer names the selected persona and its sentence: {block:?}"
    );
    Ok(())
}

/// WHEN a persona carries no sentence, THEN its Description cell is empty and the footer
/// is its name alone — never a dash with nothing after it.
#[test]
fn test_view_selector_keeps_an_empty_description_cell_empty() -> Result<()> {
    // -- Setup & Fixtures
    let selector = SelectorModel::new(SelectorKind::Agent, vec![agent_option("scribe", None)]);
    let status = LoopStatus::new("anthropic/x", Some("scribe".to_string()));

    // -- Exec
    let block = view_selector(&selector, &status, WIDE, &paint(), NOW);

    // -- Check
    let lines: Vec<&str> = block.lines().collect();
    assert_eq!(
        lines.get(2).copied(),
        Some(format!("❯ {}", agent_row("scribe", "", "*")).as_str()),
        "the description cell is empty and the mark sits in its own cell: {block:?}"
    );
    assert_eq!(
        lines.last().copied(),
        Some("  scribe"),
        "the footer is the name alone: {block:?}"
    );
    Ok(())
}

/// WHEN a description is wider than its column, THEN the cell is cut with an ellipsis and
/// the name keeps its own: the table stays aligned.
#[test]
fn test_view_selector_ellipsizes_a_description_over_its_column() -> Result<()> {
    // -- Setup & Fixtures
    let description = "a".repeat(60);
    let selector = SelectorModel::new(
        SelectorKind::Agent,
        vec![agent_option("reviewer", Some(&description))],
    );

    // -- Exec
    let block = view_selector(&selector, &idle(), WIDE, &paint(), NOW);

    // -- Check
    let row = block.lines().nth(2).ok_or("a row")?;
    assert!(
        row.starts_with("❯ reviewer"),
        "the name keeps its cell: {row:?}"
    );
    assert!(
        row.ends_with('…'),
        "the description is cut with an ellipsis: {row:?}"
    );
    assert!(
        crate::tty_loop::paint::display_width(row) <= usize::from(WIDE),
        "the row stays inside the paint width: {row:?}"
    );
    Ok(())
}

/// WHEN the paint width cannot hold the two `Min` columns, THEN the block draws the name
/// alone and no header claims columns the rows do not draw.
#[test]
fn test_view_selector_drops_the_agent_columns_under_their_floor() -> Result<()> {
    // -- Setup & Fixtures
    let selector = SelectorModel::new(
        SelectorKind::Agent,
        vec![agent_option("reviewer", Some("reads a diff and says no"))],
    );

    // -- Exec
    let block = view_selector(&selector, &idle(), 30, &paint(), NOW);

    // -- Check
    let lines: Vec<&str> = block.lines().collect();
    assert_eq!(lines.first().copied(), Some("Query:"));
    assert_eq!(
        lines.get(1).copied(),
        Some("❯ reviewer"),
        "the cells drop, the name stays: {block:?}"
    );
    assert_eq!(
        lines.len(),
        3,
        "the query line, the row and the footer: {block:?}"
    );
    Ok(())
}
