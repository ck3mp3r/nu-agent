//! The model table's goldens: the columns, the two markers, the provider heads, the
//! footer, and what the block drops when the width cannot hold it.

use crate::tty_loop::selector::{SelectorKind, SelectorModel, SelectorOption};
use crate::tty_loop::view::view_selector;

use super::super::support::{NOW, WIDE, idle, model_facts, model_option, paint, running};
use super::support::{model_footer, model_header, table_row};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The width the model table's goldens are measured at: the TUI's narrowest model popup,
/// whose identity cell holds a `provider/model` whole.
const TABLE: u16 = 60;

/// The MODEL column at [`TABLE`]: the paint width less the marker and the four fact and
/// marker cells, and the one-cell gap between each pair of columns.
const MODEL_COLUMN: usize = 30;

/// WHEN the model pool paints, THEN the block is the TUI's table as text: the column
/// names over the cells, the provider's friendly name as a head, every row carrying its
/// identity, its window, its price and its two markers, and the selected row's identity
/// on the footer row.
#[test]
fn test_view_selector_paints_the_model_table() -> Result<()> {
    // -- Setup & Fixtures
    let selector = SelectorModel::new(
        SelectorKind::Model,
        vec![
            model_option("anthropic/claude-sonnet-4", Some(200_000), true),
            model_option("openai/gpt-5", None, false),
        ],
    );
    let status = running("anthropic/claude-sonnet-4", None);

    // -- Exec
    let block = view_selector(&selector, &status, TABLE, &paint(), NOW);

    // -- Check
    let expected = [
        "Query:".to_string(),
        model_header(),
        "  anthropic".to_string(),
        format!(
            "❯ {}",
            table_row(
                "anthropic/claude-sonnet-4",
                "200k",
                "$3.00/$15.00",
                "*",
                "◆"
            )
        ),
        "  openai".to_string(),
        format!(
            "  {}",
            table_row("openai/gpt-5", "", "$3.00/$15.00", "", "")
        ),
        model_footer("anthropic/claude-sonnet-4"),
    ]
    .join("\n");
    assert_eq!(block, expected);
    Ok(())
}

/// WHEN the session runs a model, THEN its row carries the `*` and no other row does:
/// the marker is the loop's fact, not the catalog's.
#[test]
fn test_view_selector_marks_the_active_model() -> Result<()> {
    // -- Setup & Fixtures
    let selector = SelectorModel::new(
        SelectorKind::Model,
        vec![
            model_option("openai/gpt-5", Some(100_000), true),
            model_option("openai/o3", Some(100_000), true),
        ],
    );

    // -- Exec
    let marked = view_selector(&selector, &running("openai/o3", None), TABLE, &paint(), NOW);
    let unmarked = view_selector(&selector, &idle(), TABLE, &paint(), NOW);

    // -- Check
    let lines: Vec<&str> = marked.lines().collect();
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("❯   openai/gpt-5") && !line.contains('*')),
        "the row the session does not run draws no marker: {marked:?}"
    );
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("    openai/o3")
                && line.ends_with("100k     $3.00/$15.00 * ◆")),
        "the active row carries the marker in its own cell: {marked:?}"
    );
    assert!(
        !unmarked.contains('*'),
        "a session that marked no model carries none: {unmarked:?}"
    );
    Ok(())
}

/// WHEN an option's facts are absent, THEN its cells are empty — never a placeholder —
/// and the row ends where its last drawn cell does.
#[test]
fn test_view_selector_keeps_an_absent_fact_cell_empty() -> Result<()> {
    // -- Setup & Fixtures
    let selector = SelectorModel::new(
        SelectorKind::Model,
        vec![SelectorOption::model(
            "openai/gpt-5",
            model_facts("openai/gpt-5", None, None, false),
            Vec::new(),
        )],
    );

    // -- Exec
    let block = view_selector(&selector, &idle(), TABLE, &paint(), NOW);

    // -- Check
    let row = block.lines().nth(3).ok_or("a row")?;
    assert_eq!(
        row, "❯   openai/gpt-5",
        "no window, no price and no glyph leaves the identity alone"
    );
    Ok(())
}

/// WHEN the paint width drops under the table's floor, THEN the facts go and the
/// identity stays: the block cannot wrap, and a cut identity would hide which model a
/// press applies.
#[test]
fn test_view_selector_drops_the_facts_before_the_identity() -> Result<()> {
    // -- Setup & Fixtures
    let selector = SelectorModel::new(
        SelectorKind::Model,
        vec![model_option(
            "anthropic/claude-sonnet-4",
            Some(200_000),
            true,
        )],
    );

    // -- Exec
    let block = view_selector(&selector, &idle(), 40, &paint(), NOW);

    // -- Check
    assert_eq!(
        block, "Query:\n  anthropic\n❯   anthropic/claude-sonnet-4\n    anthropic/claude-sonnet-4",
        "the facts drop, and no header claims columns the rows do not draw"
    );
    Ok(())
}

/// WHEN an identity is wider than its column, THEN the cell is cut with an ellipsis and
/// the facts keep their cells: the table stays aligned.
#[test]
fn test_view_selector_ellipsizes_an_identity_over_its_column() -> Result<()> {
    // -- Setup & Fixtures
    let identity = "openrouter/anthropic/claude-opus-4.5";
    let selector = SelectorModel::new(
        SelectorKind::Model,
        vec![model_option(identity, Some(200_000), true)],
    );
    // The cell spends two of its 30 columns on the indent, so 27 characters and the
    // ellipsis are what fits.
    let clipped = format!(
        "  {}…",
        identity.chars().take(MODEL_COLUMN - 3).collect::<String>()
    );

    // -- Exec
    let block = view_selector(&selector, &idle(), TABLE, &paint(), NOW);

    // -- Check
    let row = block.lines().nth(3).ok_or("a row")?;
    assert!(
        row.contains(&clipped),
        "the identity is cut with an ellipsis: {row:?}"
    );
    assert!(
        row.ends_with("200k     $3.00/$15.00   ◆"),
        "the facts keep their cells beside the cut identity: {row:?}"
    );
    Ok(())
}

/// WHEN the paint width is the widest the TUI's model popup opens at, THEN the block and
/// its footer both fit: no row reaches past the width.
#[test]
fn test_view_selector_keeps_the_model_block_inside_the_width() -> Result<()> {
    // -- Setup & Fixtures
    let selector = SelectorModel::new(
        SelectorKind::Model,
        vec![model_option(
            "anthropic/claude-sonnet-4",
            Some(200_000),
            true,
        )],
    );

    // -- Exec
    let block = view_selector(&selector, &idle(), WIDE, &paint(), NOW);

    // -- Check
    for line in block.lines() {
        assert!(
            crate::tty_loop::paint::display_width(line) <= usize::from(WIDE),
            "no row reaches past the paint width: {line:?}"
        );
    }
    Ok(())
}
