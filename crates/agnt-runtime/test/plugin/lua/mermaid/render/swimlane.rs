//! The swimlanes family's cards: a `swimlane` header reads the flowchart body
//! through the flowchart engine, so its card is the card the same body draws under
//! `flowchart` — the cases the Nushell suite pins in `swimlanes.nu`.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::path::Path;

use serde_json::json;

use crate::plugin::engine::EvalClass;
use crate::plugin::lua::LuaEngine;

use super::super::super::support::Result;
use super::super::fixtures::{assert_rejection, mermaid_engine, refusal};
use super::pins::assert_pins;

// region:    --- Tests

/// WHEN the Lua twin draws a lane block under the `swimlane` header, THEN THE
/// card SHALL be the card the same body draws under the flowchart header, cell
/// for cell: the lanes are the flowchart's own containers, at any nesting depth,
/// under the default direction and under one the header names.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_swimlane_cards_match_the_flowchart() -> Result<()> {
    // -- Setup & Fixtures
    let lanes = "\n subgraph a [\"Lane A\"]\n  x --> y\n end\n subgraph b [\"Lane B\"]\n  p --> q\n end\n y --> p";
    let nested = "\n subgraph a [\"Lane A\"]\n  subgraph inner\n   x --> y\n  end\n end\n subgraph b [\"Lane B\"]\n  p --> q\n end\n y --> p";
    let pairs = [
        (
            format!("swimlane TB{lanes}"),
            format!("flowchart TB{lanes}"),
        ),
        (
            format!("swimlane TB{nested}"),
            format!("flowchart TB{nested}"),
        ),
        (format!("swimlane{lanes}"), format!("flowchart{lanes}")),
        (
            format!("swimlane LR{lanes}"),
            format!("flowchart LR{lanes}"),
        ),
    ];
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    for (swimlane, flowchart) in pairs {
        let card = preview(&mut engines, temp.path(), &swimlane).await?;
        let expected = preview(&mut engines, temp.path(), &flowchart).await?;
        assert_eq!(
            card, expected,
            "the swimlane card must be the flowchart card for `{swimlane}`"
        );
        assert!(
            !card.contains("unrendered"),
            "the swimlane header draws a card, got `{card}`"
        );
        for line in card.lines() {
            assert!(
                line.chars().count() <= 80,
                "a card line fits the width, got `{line}`"
            );
        }
    }
    Ok(())
}

/// WHEN a swimlane block draws its lanes under the default direction and under the
/// one the header names, THEN THE cards SHALL be the cards the same body draws under
/// the flowchart header, as `swimlanes.nu` pins the pairs.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_swimlane_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    let pins = assert_pins(&mut engines, temp.path(), "swimlanes.nu").await?;
    assert_eq!(pins, 4, "the case file pins four lane card pairs");
    Ok(())
}

/// WHEN the model calls the declared tool with a swimlane block, THEN THE call
/// SHALL answer the render record rather than reject the header as an unknown
/// family.
#[tokio::test]
async fn test_plugin_lua_mermaid_tool_accepts_the_swimlane_header() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec
    let answer = engine
        .eval_command(
            "render_mermaid",
            json!({ "content": "swimlane TB\n subgraph a [\"Lane A\"]\n  x --> y\n end" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(answer, json!({ "result": "rendered" }));
    Ok(())
}

/// WHEN a swimlane block carries a statement the flowchart grammar rejects, THEN
/// THE call SHALL fail with the three-line message naming the family the block
/// declared; a direction word outside the four the flowchart knows SHALL name the
/// word as written.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_swimlane_rejects() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec & Check
    for (source, three_lines) in [
        (
            "swimlane TB\n  A <---> B",
            "cannot render: swimlane TB\n  line 2: A <---> B\n  why: not a recognizable swimlane statement",
        ),
        (
            "swimlane XYZ\n A --> B",
            "cannot render: swimlane XYZ\n  line 1: swimlane XYZ\n  why: unknown direction XYZ",
        ),
    ] {
        let message = refusal(&engine, source).await?;
        assert_rejection(&message, three_lines);
    }
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// The preview card the Lua twin draws for `source` at width 80.
async fn preview(
    engines: &mut HashMap<u16, LuaEngine>,
    cwd: &Path,
    source: &str,
) -> Result<String> {
    let engine = match engines.entry(80) {
        Entry::Occupied(held) => held.into_mut(),
        Entry::Vacant(slot) => slot.insert(mermaid_engine(cwd, 80)?),
    };
    let answer = engine
        .eval_command(
            "render_mermaid_preview",
            json!({ "content": source }),
            EvalClass::Tool,
        )
        .await?;
    let card = answer
        .as_str()
        .ok_or_else(|| format!("the preview must answer a card, got {answer}"))?;
    Ok(card.to_string())
}

// endregion: --- Test Support
