//! The theme table's goldens: the hint row in place of a query line, the one column, and
//! the display name each row draws.

use crate::tty_loop::selector::{SelectorKind, SelectorModel};
use crate::tty_loop::view::view_selector;

use super::super::support::{NOW, WIDE, idle, paint};
use super::support::cell_option;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the theme pool paints, THEN the block is the TUI's picker as text: the hint
/// sentence above the table, the one column's name over it, and every row the theme's
/// display name — never the canonical name the confirm writes back.
#[test]
fn test_view_selector_paints_the_theme_table() -> Result<()> {
    // -- Setup & Fixtures
    let selector = SelectorModel::new(
        SelectorKind::Theme,
        vec![
            cell_option("catppuccin-mocha", "Catppuccin Mocha"),
            cell_option("nord", "Nord"),
        ],
    );

    // -- Exec
    let block = view_selector(&selector, &idle(), WIDE, &paint(), NOW);

    // -- Check
    let expected = [
        "Query:",
        "Select a color theme",
        "  Theme",
        "❯ Catppuccin Mocha",
        "  Nord",
    ]
    .join("\n");
    assert_eq!(block, expected);
    Ok(())
}

/// WHEN a theme's display name is wider than its cell, THEN the cell is cut with an
/// ellipsis and no row reaches past the width.
#[test]
fn test_view_selector_ellipsizes_a_theme_name() -> Result<()> {
    // -- Setup & Fixtures
    let display = "T".repeat(60);
    let selector = SelectorModel::new(SelectorKind::Theme, vec![cell_option("nord", &display)]);

    // -- Exec
    let block = view_selector(&selector, &idle(), 24, &paint(), NOW);

    // -- Check
    let row = block.lines().last().ok_or("a row")?;
    assert!(row.ends_with('…'), "the display name is cut: {row:?}");
    assert!(
        crate::tty_loop::paint::display_width(row) < 24,
        "the cell stops one column short of the width, as the TUI's table does: {row:?}"
    );
    Ok(())
}

/// WHEN the query names a theme's display name, THEN the row it names survives: the name
/// the row draws is the name the query matches.
#[test]
fn test_view_selector_finds_a_theme_by_its_display_name() -> Result<()> {
    // -- Setup & Fixtures
    let mut selector = SelectorModel::new(
        SelectorKind::Theme,
        vec![
            cell_option("catppuccin-mocha", "Catppuccin Mocha"),
            cell_option("nord", "Nord"),
        ],
    );

    // -- Exec
    selector.set_query("mocha");
    let block = view_selector(&selector, &idle(), WIDE, &paint(), NOW);

    // -- Check
    assert!(block.contains("Catppuccin Mocha"), "{block:?}");
    assert!(
        !block.contains("Nord"),
        "the other row is filtered out: {block:?}"
    );
    Ok(())
}
