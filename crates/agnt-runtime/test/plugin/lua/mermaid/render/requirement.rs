//! The requirement family's golden cards: the typed boxes with their field rows
//! and the relation arrows the Nushell suite pins in `requirement.nu`.

use std::collections::HashMap;

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::super::support::Result;
use super::super::fixtures::{assert_rejection, mermaid_engine, refusal};
use super::support::{assert_case, card_of, cases_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case `requirement.nu` pins, THEN THE card SHALL be
/// the card the Nushell suite expects, cell for cell, at the case's own width: the
/// kind as each box's title, the name as its first row, the field rows and the
/// relation arrows.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_requirement_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("requirement.nu")?;
    assert!(
        cases.len() == 3,
        "the Nushell suite pins three plain requirement cases, read {}",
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

/// WHEN a requirement block names a kind or a relation verb outside the vocabulary,
/// leaves a brace unpaired, relates an undeclared id, or relates an id to itself,
/// THEN THE call SHALL fail with the three-line message `requirement.nu` pins.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_requirement_rejects() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec & Check
    for (source, three_lines) in [
        (
            "requirementDiagram\n widget x {\n  id: 1\n }",
            "cannot render: requirementDiagram\n  line 2: widget x {\n  why: not a recognizable requirementDiagram statement",
        ),
        (
            "requirementDiagram\n requirement a {\n  id: 1\n }\n requirement b {\n  id: 2\n }\n a - likes -> b",
            "cannot render: requirementDiagram\n  line 8: a - likes -> b\n  why: not a recognizable requirementDiagram statement",
        ),
        (
            "requirementDiagram\n requirement a {\n  id: 1",
            "cannot render: requirementDiagram\n  line 2: requirement a {\n  why: box never closed",
        ),
        (
            "requirementDiagram\n }",
            "cannot render: requirementDiagram\n  line 2: }\n  why: no box to close",
        ),
        (
            "requirementDiagram\n requirement test_req {\n  id: 1\n }\n test_req - verifies -> test_entity",
            "cannot render: requirementDiagram\n  line 5: test_req - verifies -> test_entity\n  why: the id test_entity is not declared",
        ),
        (
            "requirementDiagram\n requirement a {\n  id: 1\n }\n a - satisfies -> a",
            "cannot render: requirementDiagram\n  line 5: a - satisfies -> a\n  why: the edge connects a to itself",
        ),
    ] {
        let message = refusal(&engine, source).await?;
        assert_rejection(&message, three_lines);
    }
    Ok(())
}

/// WHEN the model calls the declared tool with a requirement block, THEN THE call
/// SHALL reject a relation naming an undeclared id and answer the render record
/// for one whose ids are all declared.
#[tokio::test]
async fn test_plugin_lua_mermaid_tool_accepts_the_requirement_header() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec
    let rejected = refusal(
        &engine,
        "requirementDiagram\n requirement test_req {\n  id: 1\n }\n test_req - verifies -> test_entity",
    )
    .await?;
    let answer = engine
        .eval_command(
            "render_mermaid",
            json!({ "content": "requirementDiagram\n requirement test_req {\n  id: 1\n }\n element test_entity {\n  type: simulation\n }\n test_req - verifies -> test_entity" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_rejection(
        &rejected,
        "cannot render: requirementDiagram\n  line 5: test_req - verifies -> test_entity\n  why: the id test_entity is not declared",
    );
    assert_eq!(answer, json!({ "result": "rendered" }));
    Ok(())
}

// endregion: --- Tests
