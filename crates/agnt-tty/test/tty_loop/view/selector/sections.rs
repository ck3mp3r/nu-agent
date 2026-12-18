//! The section heads' goldens: where a head is painted, and that it answers no press.

use crate::tty_loop::selector::{SelectorKind, SelectorModel};
use crate::tty_loop::view::view_selector;

use super::super::support::{NOW, idle, model_option, paint};
use super::support::today;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The width the model table's goldens are measured at.
const TABLE: u16 = 60;

/// WHEN the filtered options cross a provider boundary, THEN the block paints a head per
/// provider, and the heads answer no press: the highlight covers the options alone.
#[test]
fn test_view_selector_heads_are_not_selectable() -> Result<()> {
    // -- Setup & Fixtures
    let mut selector = SelectorModel::new(
        SelectorKind::Model,
        vec![
            model_option("anthropic/claude-sonnet-4", Some(200_000), true),
            model_option("openai/gpt-5", None, false),
        ],
    );

    // -- Exec
    selector.move_down();
    let walk = selector.block(today());
    let chosen = walk.selected_or_first().unwrap_or_default();
    let rows = walk.rows;
    let block = view_selector(&selector, &idle(), TABLE, &paint(), NOW);

    // -- Check
    assert_eq!(
        rows.len(),
        4,
        "two heads and two options: no head is an option"
    );
    assert_eq!(chosen, 3, "the highlight lands on the second option");
    assert_eq!(
        selector.chosen().map(|row| row.label.as_str()),
        Some("openai/gpt-5"),
        "a press confirms the option under the highlight"
    );
    assert!(
        block
            .lines()
            .any(|line| line.starts_with("❯   openai/gpt-5")),
        "the highlight is drawn on the option, never on a head: {block:?}"
    );
    Ok(())
}

/// WHEN the query keeps one provider's rows, THEN only that provider's head is painted: a
/// section whose options the query filtered out loses its head with them.
#[test]
fn test_view_selector_drops_the_head_of_a_filtered_out_provider() -> Result<()> {
    // -- Setup & Fixtures
    let mut selector = SelectorModel::new(
        SelectorKind::Model,
        vec![
            model_option("anthropic/claude-sonnet-4", Some(200_000), true),
            model_option("openai/gpt-5", None, false),
        ],
    );

    // -- Exec
    selector.set_query("gpt");
    let block = view_selector(&selector, &idle(), TABLE, &paint(), NOW);

    // -- Check
    assert!(
        !block.contains("\n  anthropic\n"),
        "the filtered-out provider takes its head with it: {block:?}"
    );
    assert!(
        block.contains("\n  openai\n"),
        "the surviving provider keeps its head: {block:?}"
    );
    Ok(())
}

/// WHEN the query filters out every row of a section but one, THEN the section still opens
/// its head: the head groups the rows the query leaves, not the pool it came from.
#[test]
fn test_view_selector_keeps_a_head_for_a_narrowed_section() -> Result<()> {
    // -- Setup & Fixtures
    let mut selector = SelectorModel::new(
        SelectorKind::Model,
        vec![
            model_option("anthropic/claude-sonnet-4", Some(200_000), true),
            model_option("anthropic/claude-opus-4", Some(200_000), true),
            model_option("openai/gpt-5", None, false),
        ],
    );

    // -- Exec
    selector.set_query("opus");
    let block = view_selector(&selector, &idle(), TABLE, &paint(), NOW);

    // -- Check
    assert_eq!(
        block.lines().filter(|line| *line == "  anthropic").count(),
        1,
        "one head for the one surviving row: {block:?}"
    );
    Ok(())
}
