//! The pie family's golden cards: the title line, the bar rows the width ladder
//! degrades, and the verbatim fallback the Nushell suite pins in `pie.nu`.

use std::collections::HashMap;

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::super::support::Result;
use super::super::fixtures::{assert_rejection, mermaid_engine, refusal};
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of, first_case_of, preview_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case `pie.nu` pins, THEN THE card SHALL be the card
/// the Nushell suite expects, cell for cell, at the case's own width: the title
/// line, the tracks, the labels and the numbers, and the fallback for a block the
/// family rejects.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_pie_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("pie.nu")?;
    assert!(
        cases.len() == 15,
        "the Nushell suite pins fifteen plain pie cases, read {}",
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

/// WHEN the card is too narrow for a track, a name and a number, THEN THE Lua twin
/// SHALL keep the picture the way `pie.nu` pins it: the title spends its prefix
/// first, and at width 1 one `…` is the whole line.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_pie_extreme_width_case() -> Result<()> {
    // -- Setup & Fixtures
    let case = first_case_of("pie.nu", "test_pie_extreme_width")?;
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec
    let narrow = preview_of(&mut engines, temp.path(), 1, &case.source).await?;
    let card = card_of(&mut engines, temp.path(), &case).await?;

    // -- Check
    assert_case(&card, &case);
    assert_eq!(narrow, "…\n…\n…\n…", "at width 1 one ellipsis is the line");
    Ok(())
}

/// WHEN a pie block carries a value the family rejects, THEN THE call SHALL fail
/// with the three-line message `contract.nu` pins, and an unlisted header SHALL
/// draw the verbatim fallback card `pie.nu` pins.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_pie_rejects_and_falls_back() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;
    let mut engines = HashMap::new();

    // -- Exec
    let message = refusal(&engine, "pie title Pets\n  \"Dogs\": -6").await?;
    let shifted = refusal(
        &engine,
        "---\ntitle: Pets\n---\npie title Pets\n  \"Dogs\": -6",
    )
    .await?;
    let gantt = engine
        .eval_command(
            "render_mermaid_preview",
            json!({ "content": "gantt\n  title A plan" }),
            EvalClass::Tool,
        )
        .await?;
    let body = "pie title Pets\n\"Dogs\": 6\nCats: 4";
    let bare = preview_of(&mut engines, temp.path(), 40, body).await?;
    let under = preview_of(
        &mut engines,
        temp.path(),
        40,
        &format!("---\ntitle: x\n---\n{body}"),
    )
    .await?;

    // -- Check
    assert_rejection(
        &message,
        "cannot render: pie title Pets\n  line 2: \"Dogs\": -6\n  why: the value is negative",
    );
    assert_rejection(
        &shifted,
        "cannot render: pie title Pets\n  line 5: \"Dogs\": -6\n  why: the value is negative",
    );
    assert_eq!(
        gantt.as_str().ok_or("the preview must answer a card")?,
        "mermaid: unrendered — source follows\ngantt\n  title A plan"
    );
    assert_eq!(
        under, bare,
        "a pie block under frontmatter draws the bare card"
    );
    Ok(())
}

/// WHEN a pie block is drawn at width one, behind an unlisted header, or at every
/// width the suite sweeps, THEN THE Lua twin SHALL keep the card `pie.nu` pins and
/// SHALL draw no line past the width it was given.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_pie_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    let pins = assert_pins(&mut engines, temp.path(), "pie.nu").await?;
    assert_eq!(
        pins, 163,
        "the case file pins the width sweep one rung at a time"
    );
    Ok(())
}

// endregion: --- Tests
