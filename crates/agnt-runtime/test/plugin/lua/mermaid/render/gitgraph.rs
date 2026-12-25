//! The gitgraph family's golden cards: the commits on their branch rails, the
//! elbows a branch and a merge draw and the tags the Nushell suite pins in
//! `gitgraph.nu`.
//!
//! The `id:` and `tag:` attributes are read by plain text search in both plugins:
//! neither parses the quoted value, so the two agree on every input the suite pins
//! and on the text a value carries.

use std::collections::HashMap;

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::super::support::Result;
use super::super::fixtures::{assert_rejection, mermaid_engine, refusal};
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of, preview_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case `gitgraph.nu` pins, THEN THE card SHALL be
/// the card the Nushell suite expects, cell for cell, at the case's own width: the
/// rail runs, the dots, the elbows and the labels above and below the dots.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_gitgraph_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("gitgraph.nu")?;
    assert!(
        cases.len() == 5,
        "the Nushell suite pins five plain gitgraph cases, read {}",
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

/// WHEN a commit carries the `type` and `order` attributes, THEN THE card SHALL be
/// the card the same commits without them draw: the pair is accepted and stays
/// out of the card.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_gitgraph_type_and_order_attributes_ignored() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();
    let plain = "gitGraph\n commit id: \"one\"\n commit id: \"two\"";
    let attributed =
        "gitGraph\n commit id: \"one\" type: HIGHLIGHT order: 2\n commit id: \"two\" type: REVERSE";

    // -- Exec
    let bare = preview_of(&mut engines, temp.path(), 80, plain).await?;
    let marked = preview_of(&mut engines, temp.path(), 80, attributed).await?;

    // -- Check
    assert_eq!(marked, bare, "type and order stay out of the card");
    Ok(())
}

/// WHEN a commit carries the `type` and `order` attributes, THEN THE card SHALL be
/// the card the plain commits draw, as `gitgraph.nu` pins the pair.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_gitgraph_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    let pins = assert_pins(&mut engines, temp.path(), "gitgraph.nu").await?;
    assert_eq!(pins, 1, "the case file pins one attributed-commit card");
    Ok(())
}

/// WHEN a gitgraph statement stands outside the accepted set, carries an
/// attribute its kind does not take, or merges a branch the block never declared,
/// THEN THE call SHALL fail with the three-line message `gitgraph.nu` pins.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_gitgraph_rejects() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec & Check
    for (source, three_lines) in [
        (
            "gitGraph\n commit id: \"one\"\n cherry-pick id: \"one\"",
            "cannot render: gitGraph\n  line 3: cherry-pick id: \"one\"\n  why: not a recognizable gitGraph statement",
        ),
        (
            "gitGraph\n frobnicate",
            "cannot render: gitGraph\n  line 2: frobnicate\n  why: not a recognizable gitGraph statement",
        ),
        (
            "gitGraph\n commit id: \"one\"\n branch dev\n commit\n checkout main\n merge dev tag: \"nope\"",
            "cannot render: gitGraph\n  line 6: merge dev tag: \"nope\"\n  why: not a recognizable gitGraph statement",
        ),
        (
            "gitGraph\n commit id: \"one\"\n branch dev\n commit\n checkout main\n merge dev type: HIGHLIGHT",
            "cannot render: gitGraph\n  line 6: merge dev type: HIGHLIGHT\n  why: not a recognizable gitGraph statement",
        ),
        (
            "gitGraph\n commit\n merge ghost",
            "cannot render: gitGraph\n  line 3: merge ghost\n  why: the branch ghost is not declared",
        ),
    ] {
        let message = refusal(&engine, source).await?;
        assert_rejection(&message, three_lines);
    }
    Ok(())
}

/// WHEN the model calls the declared tool with either gitgraph header, THEN THE
/// call SHALL answer the render record.
#[tokio::test]
async fn test_plugin_lua_mermaid_tool_accepts_the_gitgraph_headers() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec & Check
    for token in ["gitGraph", "gitgraph"] {
        let answer = engine
            .eval_command(
                "render_mermaid",
                json!({ "content": format!("{token}\n commit id: \"one\"\n branch dev\n commit") }),
                EvalClass::Tool,
            )
            .await?;
        assert_eq!(answer, json!({ "result": "rendered" }));
    }
    Ok(())
}

// endregion: --- Tests
