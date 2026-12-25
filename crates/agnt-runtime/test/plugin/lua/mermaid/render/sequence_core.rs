//! The sequence family's golden cards: the participant boxes over their lifelines,
//! the arrows, its notes, its `autonumber` prefix and the lane ladder's narrow
//! rungs, as the Nushell suite pins them in `sequence-core.nu` and `sequence.nu`.

use std::collections::HashMap;

use super::super::super::support::Result;
use super::super::fixtures::{assert_rejection, mermaid_engine, refusal};
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of, first_case_of, preview_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case `sequence-core.nu` pins, THEN THE card SHALL be
/// the card the Nushell suite expects, cell for cell, at the case's own width: the
/// participant boxes, the lifelines, the arrow rows, the notes and the numbering.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_sequence_core_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("sequence-core.nu")?;
    assert!(
        cases.len() == 14,
        "the Nushell suite pins fourteen plain sequence-core cases, read {}",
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

/// WHEN the Lua twin draws each case `sequence.nu` pins, THEN THE card SHALL be the
/// card the Nushell suite expects at the narrow width: the compact spacing, the
/// tight rung and the dashed shaft sent rightward.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_sequence_narrow_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("sequence.nu")?;
    assert!(
        cases.len() == 3,
        "the Nushell suite pins three plain narrow-width sequence cases, read {}",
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

/// WHEN the card is exactly the tight rung's floor for two lanes, THEN THE Lua twin
/// SHALL draw every box whole, and one cell narrower SHALL take the clip: the second
/// box's right border falls away rather than spilling past the card.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_sequence_bare_floor_boundary() -> Result<()> {
    // -- Setup & Fixtures
    let case = first_case_of("sequence.nu", "test_sequence_bare_floor_boundary")?;
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec
    let card = card_of(&mut engines, temp.path(), &case).await?;
    let clipped = preview_of(&mut engines, temp.path(), 6, &case.source).await?;

    // -- Check
    assert_case(&card, &case);
    assert_eq!(
        clipped.lines().next(),
        Some("┌A┐ ┌B"),
        "one cell narrower clips the second box's right border"
    );
    Ok(())
}

/// WHEN a `sequence-core.nu` block pins a second card in the same case, THEN THE Lua
/// twin SHALL draw that card too: the note over one lane, the actor face with an
/// alias, and the short `sequence` header.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_sequence_extra_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();
    let cards = [
        (
            "sequenceDiagram\n  note over A: x\n  A->>B: hi",
            "┌─A─┐       ┌─B─┐\n┌ x ┐         │\n  │    hi     │\n  │──────────▶│",
        ),
        (
            "sequenceDiagram\n  actor A as Alice\n  actor B\n  A->>B: hi",
            "┌─☺ Alice─┐   ┌─☺ B─┐\n     │    hi     │\n     │──────────▶│",
        ),
        (
            "sequence\n  A->>B: hi",
            "┌─A─┐       ┌─B─┐\n  │    hi     │\n  │──────────▶│",
        ),
    ];

    // -- Exec & Check
    for (source, expected) in cards {
        let card = preview_of(&mut engines, temp.path(), 80, source).await?;
        assert_eq!(card, expected, "the card for `{source}`");
    }
    Ok(())
}

/// WHEN a sequence block names a note form or an `autonumber` form the family does
/// not take, THEN THE preview SHALL draw the verbatim source and the tool SHALL fail
/// with the three-line message `contract.nu` pins.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_sequence_rejects_and_falls_back() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;
    let mut engines = HashMap::new();
    let marker = "mermaid: unrendered — source follows";

    // -- Exec & Check
    for source in [
        "sequenceDiagram\n  A->>B: hi\n  note : text",
        "sequenceDiagram\n  autonumber 10\n  A->>B: hi",
        "sequenceDiagram\n  note over A\n  A->>B: hi",
    ] {
        let card = preview_of(&mut engines, temp.path(), 80, source).await?;
        assert_eq!(card.lines().next(), Some(marker), "the card for `{source}`");
    }
    let message = refusal(&engine, "sequenceDiagram\n  participant A\n  A->>+B: x").await?;
    let body = "sequenceDiagram\n participant A\n A->>B: hi";
    let bare = preview_of(&mut engines, temp.path(), 80, body).await?;
    let under = preview_of(
        &mut engines,
        temp.path(),
        80,
        &format!("---\ntitle: x\n---\n{body}"),
    )
    .await?;
    assert_rejection(
        &message,
        "cannot render: sequenceDiagram\n  line 3: A->>+B: x\n  why: activation never closed",
    );
    assert_eq!(
        under, bare,
        "a sequence block under frontmatter draws the bare card"
    );
    Ok(())
}

/// WHEN a sequence case pins a note row, an actor face, the short `sequence`
/// header or the one-cell-narrower clip beside its golden card, THEN THE Lua twin
/// SHALL draw the card `sequence-core.nu` and `sequence.nu` pin for each of them.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_sequence_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    for (file, count) in [("sequence-core.nu", 14), ("sequence.nu", 4)] {
        let pins = assert_pins(&mut engines, temp.path(), file).await?;
        assert_eq!(pins, count, "the case file `{file}` pins {count} cards");
    }
    Ok(())
}

// endregion: --- Tests
