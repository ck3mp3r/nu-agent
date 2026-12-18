//! The level popup's goldens: the Reasoning title, the one Level column, and the level
//! words its rows draw.

use crate::tty_loop::selector::{SelectorKind, SelectorModel};
use crate::tty_loop::view::view_selector;

use super::super::support::{NOW, WIDE, idle, paint};
use super::support::cell_option;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the level popup paints, THEN the block names the reasoning levels: the `Level`
/// column over the rows, and `Default` first — the row the model runs when the session
/// selects no level — then the levels the catalog lists.
#[test]
fn test_view_selector_paints_the_level_popup() -> Result<()> {
    // -- Setup & Fixtures
    let selector = SelectorModel::new(
        SelectorKind::ModelLevel,
        vec![
            cell_option("anthropic/claude-sonnet-4", "Default"),
            cell_option("anthropic/claude-sonnet-4#low", "low"),
            cell_option("anthropic/claude-sonnet-4#high", "high"),
        ],
    );

    // -- Exec
    let block = view_selector(&selector, &idle(), WIDE, &paint(), NOW);

    // -- Check
    let expected = ["Query:", "  Level", "❯ Default", "  low", "  high"].join("\n");
    assert_eq!(block, expected);
    Ok(())
}

/// WHEN the level pool is opened as the model picker's second step, THEN `Esc` returns to
/// the model list with the selection kept: the row the step was taken from is still the
/// one the highlight stands on.
#[test]
fn test_selector_step_back_keeps_the_model_selection() -> Result<()> {
    // -- Setup & Fixtures
    let mut selector = SelectorModel::new(
        SelectorKind::Model,
        vec![
            cell_option("anthropic/claude-sonnet-4", "one"),
            cell_option("openai/gpt-5", "two"),
        ],
    );
    selector.move_down();
    let taken = selector.chosen().map(|row| row.label.clone());

    // -- Exec
    selector.restart(
        SelectorKind::ModelLevel,
        vec![cell_option("openai/gpt-5", "Default")],
    );
    let stepped = selector.step_back();

    // -- Check
    assert_eq!(taken.as_deref(), Some("openai/gpt-5"));
    assert!(stepped, "the step back found the pool it came from");
    assert_eq!(selector.kind(), SelectorKind::Model);
    assert_eq!(
        selector.chosen().map(|row| row.label.as_str()),
        Some("openai/gpt-5"),
        "the row the step was taken from is still highlighted"
    );
    assert!(
        !selector.step_back(),
        "a picker the line opened has no pool behind it"
    );
    Ok(())
}
