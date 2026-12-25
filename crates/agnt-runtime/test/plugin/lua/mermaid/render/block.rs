//! The block family's golden cards: the author-placed box grid, its spans, its
//! composites, its `space` cells and its connectors — the cases the Nushell suite
//! pins in `block.nu`.

use std::collections::HashMap;

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::super::support::Result;
use super::super::fixtures::{assert_rejection, mermaid_engine, refusal};
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of, first_case_of, preview_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case `block.nu` pins, THEN THE card SHALL be the
/// card the Nushell suite expects, cell for cell, at the case's own width: the
/// spanned columns, the `space` cell and the elbow connector.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_block_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("block.nu")?;
    assert!(
        cases.len() == 5,
        "the Nushell suite pins five plain block cases, read {}",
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

/// WHEN the Lua twin draws a composite block and a block whose boxes share a row,
/// THEN THE cards SHALL be the cards `block.nu` pins: the composite's own `columns`
/// grid inside its walls, and the straight connector across the gutter.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_block_composite_and_connector_cases() -> Result<()> {
    // -- Setup & Fixtures
    let names = [
        "test_block_nested_composite_keeps_its_walls",
        "test_block_aligned_connectors",
    ];
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    for name in names {
        let case = first_case_of("block.nu", name)?;
        let card = card_of(&mut engines, temp.path(), &case).await?;
        assert_case(&card, &case);
    }
    Ok(())
}

/// WHEN a block case draws the spanned composite, the connector that drops a row or
/// the widest column count, THEN THE Lua twin SHALL draw the card `block.nu` pins
/// for each of them.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_block_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    let pins = assert_pins(&mut engines, temp.path(), "block.nu").await?;
    assert_eq!(
        pins, 6,
        "the case file pins six cards the plain reader skips"
    );
    Ok(())
}

/// WHEN a block block names no `columns` line before its first block, asks for the
/// `auto` balance, connects a box to itself, declares more bands than the card can
/// hold, or carries a statement the vocabulary does not name, THEN THE call SHALL
/// fail with the three-line message `block.nu` pins — and the self-edge SHALL draw
/// the verbatim fallback card rather than a crash.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_block_rejects() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec & Check
    for (source, three_lines) in [
        (
            "block\n a\n b",
            "cannot render: block\n  line 2: a\n  why: columns is not declared",
        ),
        (
            "block\n columns auto\n a",
            "cannot render: block\n  line 2: columns auto\n  why: the auto balance is not supported",
        ),
        (
            "block\n columns 2\n a\n a --> a",
            "cannot render: block\n  line 4: a --> a\n  why: a box cannot connect to itself",
        ),
        (
            "block\n columns 10000000\n a",
            "cannot render: block\n  line 2: columns 10000000\n  why: the columns count is too large",
        ),
        (
            "block\n columns 33\n a",
            "cannot render: block\n  line 2: columns 33\n  why: the columns count is too large",
        ),
        (
            "block\n columns 2\n blockArrowId<[\"Label\"]>(right)",
            "cannot render: block\n  line 3: blockArrowId<[\"Label\"]>(right)\n  why: not a recognizable block statement",
        ),
    ] {
        let message = refusal(&engine, source).await?;
        assert_rejection(&message, three_lines);
    }
    Ok(())
}

/// WHEN a block block stands at the widest column count the renderer allows, THEN
/// THE tool SHALL accept it and the preview SHALL draw the one box it holds.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_block_accepts_the_widest_columns() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;
    let source = "block\n columns 32\n a";

    // -- Exec
    let answer = engine
        .eval_command(
            "render_mermaid",
            json!({ "content": source }),
            EvalClass::Tool,
        )
        .await?;
    let card = engine
        .eval_command(
            "render_mermaid_preview",
            json!({ "content": source }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(answer, json!({ "result": "rendered" }));
    assert_eq!(card.as_str(), Some("┌───┐\n│ a │\n└───┘"));
    Ok(())
}

/// WHEN a block block writes its column count in a spelling outside the decimal
/// form its own description declares, THEN THE call SHALL fail naming the line, and
/// THE preview SHALL draw the verbatim fallback card.
///
/// The Nushell plugin reads `columns 0x10` as sixteen through its own `into int`
/// and draws the one box, and reads `columns 1_000` as too large; the shipped
/// suite pins neither spelling, so the twin accepts the decimal form alone and the
/// divergence stands recorded here rather than left to drift.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_block_exotic_columns_rejects() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    for word in ["0x10", "1_000"] {
        let source = format!("block\n columns {word}\n a");
        let message = refusal(&engine, &source).await?;
        assert_rejection(
            &message,
            &format!(
                "cannot render: block\n  line 2: columns {word}\n  why: not a recognizable block statement"
            ),
        );
        let card = preview_of(&mut engines, temp.path(), 40, &source).await?;
        assert_eq!(
            card,
            format!("mermaid: unrendered — source follows\n{source}"),
            "the preview prints the source as it arrived"
        );
    }
    Ok(())
}

/// WHEN the preview draws a block the block parse rejects, THEN THE card SHALL be
/// the verbatim fallback card `block.nu` pins rather than a crash or a partial
/// drawing.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_block_self_edge_falls_back() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 40)?;
    let source = "block\n columns 2\n a\n a --> a";

    // -- Exec
    let card = engine
        .eval_command(
            "render_mermaid_preview",
            json!({ "content": source }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(
        card.as_str(),
        Some("mermaid: unrendered — source follows\nblock\n columns 2\n a\n a --> a")
    );
    Ok(())
}

// endregion: --- Tests
