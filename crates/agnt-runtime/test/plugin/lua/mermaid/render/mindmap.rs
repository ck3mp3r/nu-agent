//! The mindmap family's golden cards: the root box on its top-centre band, the
//! alternating columns on their rails and the node forms the Nushell suite pins in
//! `mindmap.nu`.

use std::collections::HashMap;

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::super::support::Result;
use super::super::fixtures::{assert_rejection, mermaid_engine, refusal};
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of, preview_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case `mindmap.nu` pins, THEN THE card SHALL be the
/// card the Nushell suite expects, cell for cell, at the case's own width: the
/// root box, the left and right columns on their rails, and the node forms.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_mindmap_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("mindmap.nu")?;
    assert!(
        cases.len() == 4,
        "the Nushell suite pins four plain mindmap cases, read {}",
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

/// WHEN a mindmap block sits under a leading frontmatter block, THEN THE card
/// SHALL be the card the bare block draws, and a reject inside the block SHALL
/// still name the physical line the node sits on.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_mindmap_frontmatter_keeps_physical_lines() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;
    let mut engines = HashMap::new();
    let body = "mindmap\n root\n  one\n  two\n   three";

    // -- Exec
    let bare = preview_of(&mut engines, temp.path(), 80, body).await?;
    let under = preview_of(
        &mut engines,
        temp.path(),
        80,
        &format!("---\ntitle: x\n---\n{body}"),
    )
    .await?;
    let message = refusal(
        &engine,
        "---\ntitle: x\n---\nmindmap\n root\n  one\n      deep",
    )
    .await?;

    // -- Check
    assert_eq!(under, bare, "frontmatter leaves the mindmap card unchanged");
    assert_rejection(
        &message,
        "cannot render: mindmap\n  line 7: deep\n  why: the node deep jumps more than one level",
    );
    Ok(())
}

/// WHEN a mindmap block sits under a leading frontmatter block, THEN THE card SHALL
/// be the card the bare block draws, as `mindmap.nu` pins the pair.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_mindmap_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    let pins = assert_pins(&mut engines, temp.path(), "mindmap.nu").await?;
    assert_eq!(pins, 1, "the case file pins one frontmatter card pair");
    Ok(())
}

/// WHEN a mindmap node jumps more than one level, opens a foreign shape's
/// brackets, or the block declares no node at all, THEN THE call SHALL fail with
/// the three-line message `mindmap.nu` pins.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_mindmap_rejects() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec & Check
    for (source, three_lines) in [
        (
            "mindmap\n root\n  one\n      deep",
            "cannot render: mindmap\n  line 4: deep\n  why: the node deep jumps more than one level",
        ),
        (
            "mindmap\n root\n  ((circled))",
            "cannot render: mindmap\n  line 3: ((circled))\n  why: not a recognizable mindmap statement",
        ),
        (
            "mindmap\n root\n  {{hexagon}}",
            "cannot render: mindmap\n  line 3: {{hexagon}}\n  why: not a recognizable mindmap statement",
        ),
        (
            "mindmap",
            "cannot render: mindmap\n  line 1: mindmap\n  why: no nodes declared",
        ),
    ] {
        let message = refusal(&engine, source).await?;
        assert_rejection(&message, three_lines);
    }
    Ok(())
}

/// WHEN the model calls the declared tool with a mindmap block, THEN THE call
/// SHALL answer the render record.
#[tokio::test]
async fn test_plugin_lua_mermaid_tool_accepts_the_mindmap_header() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec
    let answer = engine
        .eval_command(
            "render_mermaid",
            json!({ "content": "mindmap\n root\n  one\n  two\n   three" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(answer, json!({ "result": "rendered" }));
    Ok(())
}

// endregion: --- Tests
