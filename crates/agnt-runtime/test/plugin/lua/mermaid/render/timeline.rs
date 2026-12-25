//! The timeline family's golden cards: the period columns with their header boxes
//! and event rows, the width ladder and the rejects the Nushell suite pins in
//! `timeline.nu`.

use std::collections::HashMap;

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::super::support::Result;
use super::super::fixtures::{assert_rejection, mermaid_engine, refusal};
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of, preview_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case `timeline.nu` pins, THEN THE card SHALL be
/// the card the Nushell suite expects, cell for cell, at the case's own width: one
/// column per period in declaration order, the period in its header box over the
/// plain event rows, and the band cut to the card.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_timeline_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("timeline.nu")?;
    assert!(
        cases.len() == 5,
        "the Nushell suite pins five plain timeline cases, read {}",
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

/// WHEN a timeline block carries `title` and `section` lines, THEN THE card SHALL
/// be the card the body without them draws, and their physical lines SHALL still
/// count for a later reject.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_timeline_title_and_section_draw_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;
    let mut engines = HashMap::new();
    let bare = "timeline\n 2021 : Event A\n 2022 : Event B";
    let wrapped = "timeline\n title History\n section Early\n 2021 : Event A\n 2022 : Event B";

    // -- Exec
    let plain = preview_of(&mut engines, temp.path(), 80, bare).await?;
    let headed = preview_of(&mut engines, temp.path(), 80, wrapped).await?;
    let message = refusal(&engine, "timeline\n title History\n : Event").await?;

    // -- Check
    assert_eq!(headed, plain, "title and section draw nothing");
    assert_rejection(
        &message,
        "cannot render: timeline\n  line 3: : Event\n  why: the period is missing before the :",
    );
    Ok(())
}

/// WHEN a timeline block carries `title` and `section` lines, THEN THE card SHALL
/// be the card the body without them draws, as `timeline.nu` pins the pair.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_timeline_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    let pins = assert_pins(&mut engines, temp.path(), "timeline.nu").await?;
    assert_eq!(pins, 1, "the case file pins one titled-band card");
    Ok(())
}

/// WHEN a timeline statement stands outside the vocabulary, an event line opens
/// with `:`, or the body declares no period at all, THEN THE call SHALL fail with
/// the three-line message `timeline.nu` pins.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_timeline_rejects() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec & Check
    for (source, three_lines) in [
        (
            "timeline\n 2021 : Event A\n style 2021 fill:#f00",
            "cannot render: timeline\n  line 3: style 2021 fill:#f00\n  why: not a recognizable timeline statement",
        ),
        (
            "timeline\n : Event",
            "cannot render: timeline\n  line 2: : Event\n  why: the period is missing before the :",
        ),
        (
            "timeline\n title Only",
            "cannot render: timeline\n  line 1: timeline\n  why: no nodes declared",
        ),
    ] {
        let message = refusal(&engine, source).await?;
        assert_rejection(&message, three_lines);
    }
    Ok(())
}

/// WHEN the model calls the declared tool with a timeline block, THEN THE call
/// SHALL answer the render record.
#[tokio::test]
async fn test_plugin_lua_mermaid_tool_accepts_the_timeline_header() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec
    let answer = engine
        .eval_command(
            "render_mermaid",
            json!({ "content": "timeline\n 2021 : Event A\n 2022 : Event B" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(answer, json!({ "result": "rendered" }));
    Ok(())
}

// endregion: --- Tests
