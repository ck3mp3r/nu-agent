//! The palette block's goldens: the one surface whose row is a label and a sentence, with
//! no columns, no heads and no footer.

use crate::tty_loop::selector::{SelectorKind, SelectorModel, SelectorOption};
use crate::tty_loop::view::view_selector;

use super::super::support::{NOW, WIDE, composer, idle, paint};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the palette paints, THEN its query line and its rows are the ones the TUI's palette
/// draws: the query line spells what the user typed, and nothing else about the block moved.
#[test]
fn test_view_selector_palette_block_is_the_landed_one() -> Result<()> {
    // -- Setup & Fixtures
    let model = composer("/mo");
    let selector = model.selector().ok_or("the palette should be open")?;

    // -- Exec
    let block = view_selector(selector, &idle(), WIDE, &paint(), NOW);

    // -- Check
    let lines: Vec<&str> = block.lines().collect();
    assert_eq!(lines.len(), 2, "the query line and one row: {block:?}");
    assert_eq!(lines[0], "Query: mo");
    assert_eq!(lines[1], "❯ /models  Switch the active model");
    Ok(())
}

/// WHEN a command opens a picker, THEN its row draws the sentence beside the label and no
/// column, head or footer: the palette's row is the command itself.
#[test]
fn test_view_selector_palette_draws_no_table() -> Result<()> {
    // -- Setup & Fixtures
    let selector = SelectorModel::new(
        SelectorKind::Palette,
        vec![
            SelectorOption::row("alpha", "the first"),
            SelectorOption::row("beta", "the second"),
            SelectorOption::row("gamma", ""),
        ],
    );

    // -- Exec
    let block = view_selector(&selector, &idle(), WIDE, &paint(), NOW);

    // -- Check
    let expected = "Query:\n❯ alpha  the first\n  beta  the second\n  gamma";
    assert_eq!(block, expected, "no header and no footer: {block:?}");
    Ok(())
}
