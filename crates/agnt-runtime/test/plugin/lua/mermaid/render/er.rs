//! The er family's golden cards: the entity boxes with their attribute rows, the
//! crow's-foot relation ends and the relation labels the Nushell suite pins in
//! `er.nu`.

use std::collections::HashMap;

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::super::support::Result;
use super::super::fixtures::{assert_rejection, mermaid_engine, refusal};
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of, first_case_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case `er.nu` pins, THEN THE card SHALL be the card
/// the Nushell suite expects, cell for cell, at the case's own width: the entity
/// boxes with their attribute rows, the relation ends and the labels.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_er_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("er.nu")?;
    assert!(
        cases.len() == 4,
        "the Nushell suite pins four plain er cases, read {}",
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

/// WHEN the Lua twin draws the bare-mention case `er.nu` pins, THEN THE card SHALL
/// be the card the Nushell suite expects: a relation between two bare mentions
/// declares both boxes, and its bar pair stands in the four channel cells.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_er_bare_mention_case() -> Result<()> {
    // -- Setup & Fixtures
    let case = first_case_of("er.nu", "test_er_bare_mentions_and_bar_circle_ends")?;
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec
    let card = card_of(&mut engines, temp.path(), &case).await?;

    // -- Check
    assert_case(&card, &case);
    Ok(())
}

/// WHEN an er case draws the paired circle ends, the crow's-foot ends or the both-ends
/// card, THEN THE Lua twin SHALL draw the card `er.nu` pins for each of them.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_er_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    let pins = assert_pins(&mut engines, temp.path(), "er.nu").await?;
    assert_eq!(
        pins, 5,
        "the case file pins five cards the plain reader skips"
    );
    Ok(())
}

/// WHEN an er block leaves an entity block open, writes a statement outside the
/// vocabulary, or relates an entity to itself, THEN THE call SHALL fail with the
/// three-line message `er.nu` pins.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_er_rejects() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec & Check
    for (source, three_lines) in [
        (
            "erDiagram\n A {\n  int customerId PK",
            "cannot render: erDiagram\n  line 2: A {\n  why: entity block never closed",
        ),
        (
            "erDiagram\n }",
            "cannot render: erDiagram\n  line 2: }\n  why: no entity block to close",
        ),
        (
            "erDiagram\n A ||-->< B",
            "cannot render: erDiagram\n  line 2: A ||-->< B\n  why: not a recognizable erDiagram statement",
        ),
        (
            "erDiagram\n A {\n  int\n }",
            "cannot render: erDiagram\n  line 3: int\n  why: an attribute names a type and a name",
        ),
        (
            "erDiagram\n CUSTOMER ||--o{ CUSTOMER : self",
            "cannot render: erDiagram\n  line 2: CUSTOMER ||--o{ CUSTOMER : self\n  why: the edge connects CUSTOMER to itself",
        ),
    ] {
        let message = refusal(&engine, source).await?;
        assert_rejection(&message, three_lines);
    }
    Ok(())
}

/// WHEN the model calls the declared tool with an er block, THEN THE call SHALL
/// answer the render record.
#[tokio::test]
async fn test_plugin_lua_mermaid_tool_accepts_the_er_header() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec
    let answer = engine
        .eval_command(
            "render_mermaid",
            json!({ "content": "erDiagram\n CUSTOMER ||--o{ ORDER : places" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(answer, json!({ "result": "rendered" }));
    Ok(())
}

// endregion: --- Tests
