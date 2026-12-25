//! The c4 family's golden cards: the typed boxes with their label, tech and
//! description rows, the boundary walls and the `Rel` arrows the Nushell suite pins
//! in `c4.nu`.

use std::collections::HashMap;

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::super::support::Result;
use super::super::fixtures::{assert_rejection, mermaid_engine, refusal};
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case `c4.nu` pins, THEN THE card SHALL be the card
/// the Nushell suite expects, cell for cell, at the case's own width: the box rows,
/// the boundary walls and the relation arrows.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_c4_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("c4.nu")?;
    assert!(
        cases.len() == 7,
        "the Nushell suite pins seven plain c4 cases, read {}",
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

/// WHEN a c4 case loops over the four directed relation forms, THEN THE Lua twin
/// SHALL draw the card `c4.nu` pins for each of them.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_c4_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    let pins = assert_pins(&mut engines, temp.path(), "c4.nu").await?;
    assert_eq!(pins, 4, "the case file pins four directed relation cards");
    Ok(())
}

/// WHEN the model calls the declared tool with any of the five c4 headers, THEN THE
/// call SHALL answer the render record.
#[tokio::test]
async fn test_plugin_lua_mermaid_tool_accepts_the_c4_headers() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec & Check
    for token in [
        "C4Context",
        "C4Container",
        "C4Component",
        "C4Dynamic",
        "C4Deployment",
    ] {
        let answer = engine
            .eval_command(
                "render_mermaid",
                json!({ "content": format!("{token}\n System(a, \"A\", \"Does it\")") }),
                EvalClass::Tool,
            )
            .await?;
        assert_eq!(answer, json!({ "result": "rendered" }));
    }
    Ok(())
}

/// WHEN a c4 block leaves a boundary open, closes one that stands open nowhere, or
/// relates an id no statement declared, THEN THE call SHALL fail with the three-line
/// message `c4.nu` pins.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_c4_rejects() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec & Check
    for (source, three_lines) in [
        (
            "C4Context\n System(a, \"A\", \"x\")\n }",
            "cannot render: C4Context\n  line 3: }\n  why: no boundary to close",
        ),
        (
            "C4Context\n System_Boundary(b, \"B\") {\n  System(a, \"A\", \"x\")",
            "cannot render: C4Context\n  line 2: System_Boundary(b, \"B\") {\n  why: boundary never closed",
        ),
        (
            "C4Context\n System(a, \"A\", \"x\")\n Rel(a, ghost, \"r\")",
            "cannot render: C4Context\n  line 3: Rel(a, ghost, \"r\")\n  why: the id ghost is not declared",
        ),
    ] {
        let message = refusal(&engine, source).await?;
        assert_rejection(&message, three_lines);
    }
    Ok(())
}

// endregion: --- Tests
