//! The kanban family's golden cards: one box per column with its card rows, the
//! width ladder and the rejects the Nushell suite pins in `kanban.nu`.

use std::collections::HashMap;

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::super::support::Result;
use super::super::fixtures::{assert_rejection, mermaid_engine, refusal};
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of, preview_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case `kanban.nu` pins, THEN THE card SHALL be the
/// card the Nushell suite expects, cell for cell, at the case's own width: one box
/// per column side by side, the column name the title row and one row per card.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_kanban_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("kanban.nu")?;
    assert!(
        cases.len() == 4,
        "the Nushell suite pins four plain kanban cases, read {}",
        cases.len()
    );
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    for case in &cases {
        let card = card_of(&mut engines, temp.path(), case).await?;
        assert_case(&card, case);
    }
    Ok(())
}

/// WHEN a column or a card carries an `@{ ... }` suffix, THEN THE card SHALL be
/// the card the same lines without it draw: the metadata accepts and draws
/// nothing.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_kanban_metadata_suffix_draws_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();
    let bare = "kanban\n Todo\n  task1\n  task2";
    let marked = "kanban\n Todo @{ assigned: \"alice\" }\n  task1 @{ assigned: \"bob\", ticket: \"ABC-1\" }\n  task2 @{ priority: High }";

    // -- Exec
    let plain = preview_of(&mut engines, temp.path(), 80, bare).await?;
    let suffixed = preview_of(&mut engines, temp.path(), 80, marked).await?;

    // -- Check
    assert_eq!(suffixed, plain, "the metadata suffix draws nothing");
    Ok(())
}

/// WHEN a column or a card carries an `@{ ... }` suffix, THEN THE card SHALL be
/// the card the same lines without it draw, as `kanban.nu` pins the pair.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_kanban_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    let pins = assert_pins(&mut engines, temp.path(), "kanban.nu").await?;
    assert_eq!(pins, 1, "the case file pins one metadata-suffix card pair");
    Ok(())
}

/// WHEN a card lands off its column's one nesting level, a line opens a foreign
/// shape's brackets, or the block declares no column at all, THEN THE call SHALL
/// fail with the three-line message `kanban.nu` pins.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_kanban_rejects() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec & Check
    for (source, three_lines) in [
        (
            "kanban\n Todo\n  task1\n    deep",
            "cannot render: kanban\n  line 4: deep\n  why: the card deep jumps more than one level",
        ),
        (
            "kanban\n ((circle))",
            "cannot render: kanban\n  line 2: ((circle))\n  why: not a recognizable kanban statement",
        ),
        (
            "kanban",
            "cannot render: kanban\n  line 1: kanban\n  why: no nodes declared",
        ),
    ] {
        let message = refusal(&engine, source).await?;
        assert_rejection(&message, three_lines);
    }
    Ok(())
}

/// WHEN the model calls the declared tool with a kanban block, THEN THE call
/// SHALL answer the render record.
#[tokio::test]
async fn test_plugin_lua_mermaid_tool_accepts_the_kanban_header() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec
    let answer = engine
        .eval_command(
            "render_mermaid",
            json!({ "content": "kanban\n Todo\n  task1\n Done\n  task3" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(answer, json!({ "result": "rendered" }));
    Ok(())
}

// endregion: --- Tests
