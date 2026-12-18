//! The launcher block's goldens: the two-column action table `Ctrl-P` opens, which is not
//! the slash palette's label-and-sentence row.

use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::picker::PickerPools;
use crate::tty_loop::view::view_selector;

use super::super::support::{NOW, WIDE, composer, idle, paint};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the launcher paints, THEN its block is the TUI's palette table as text: the query
/// line, the `Action`/`Summary` column names, and one row per action with the highlight
/// marker in the selection column.
#[test]
fn test_view_selector_launcher_block_is_the_tui_palette_table() -> Result<()> {
    // -- Setup & Fixtures
    let selector = PickerPools::default().launcher();

    // -- Exec
    let block = view_selector(&selector, &idle(), WIDE, &paint(), NOW);

    // -- Check
    let expected = concat!(
        "Query:\n",
        "  Action    Summary\n",
        "❯ Help      View key help\n",
        "  Status    View runtime status\n",
        "  MCPs      Enable or disable MCP servers\n",
        "  Skills    List available skills\n",
        "  Plugins   List loaded and skipped plugins\n",
        "  Models    Switch the active model\n",
        "  Agents    Switch the active agent\n",
        "  Sessions  Switch to an existing session",
    );
    assert_eq!(
        block, expected,
        "the palette's two columns as text: {block:?}"
    );
    Ok(())
}

/// WHEN the highlight walks past the window, THEN the rows scroll and the ninth action
/// draws in its own row: the launcher lists nine actions over eight visible rows.
#[test]
fn test_view_selector_launcher_scrolls_to_the_last_action() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = composer("");
    model.update(LoopMsg::Key(LoopKey::CtrlP));
    for _ in 0..8 {
        model.update(LoopMsg::Key(LoopKey::Down));
    }
    let selector = model.selector().ok_or("the launcher should be open")?;

    // -- Exec
    let block = view_selector(selector, &idle(), WIDE, &paint(), NOW);

    // -- Check
    let lines: Vec<&str> = block.lines().collect();
    assert_eq!(
        lines.last().copied(),
        Some("❯ Theme     Change the color theme"),
        "the last action draws its own row: {block:?}"
    );
    Ok(())
}

/// WHEN the paint width pins the Summary floor, THEN the Action column takes the remainder
/// and marks a clipped label: the TUI's own reading at its minimum popup width.
#[test]
fn test_view_selector_launcher_pins_the_summary_floor() -> Result<()> {
    // -- Setup & Fixtures: the TUI's minimum popup, a 22-cell table.
    let mut model = composer("");
    model.update(LoopMsg::Key(LoopKey::CtrlP));
    for _ in 0..7 {
        model.update(LoopMsg::Key(LoopKey::Down));
    }
    let selector = model.selector().ok_or("the launcher should be open")?;

    // -- Exec
    let block = view_selector(selector, &idle(), 22, &paint(), NOW);

    // -- Check
    let lines: Vec<&str> = block.lines().collect();
    assert_eq!(
        lines.last().copied(),
        Some("❯ Sessi…  Switch to a…"),
        "Summary keeps its twelve cells and the label is marked: {block:?}"
    );
    Ok(())
}

/// WHEN not even the Summary floor fits, THEN the action label alone is drawn: no row
/// reaches past the width it stands in, and the label a press applies survives.
#[test]
fn test_view_selector_launcher_drops_the_columns_it_cannot_hold() -> Result<()> {
    // -- Setup & Fixtures
    let selector = PickerPools::default().launcher();

    // -- Exec
    let block = view_selector(&selector, &idle(), 12, &paint(), NOW);

    // -- Check
    let lines: Vec<&str> = block.lines().collect();
    assert_eq!(lines[1], "❯ Help", "the action keeps its label: {block:?}");
    assert!(
        !block.contains("Summary") && !block.contains("View key help"),
        "the columns the width cannot hold are dropped: {block:?}"
    );
    Ok(())
}
