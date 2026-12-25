//! The sequence family's lifeline cards: the activation bars, the `✕` a `destroy`
//! draws and the box a `create` moves down, as the Nushell suite pins them in
//! `sequence-life.nu`.

use std::collections::HashMap;

use super::super::super::support::Result;
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of, preview_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case `sequence-life.nu` pins, THEN THE card SHALL be
/// the card the Nushell suite expects, cell for cell, at the case's own width: the
/// activation bars, the `✕` of a destroyed lane and the box of a created one.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_sequence_life_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("sequence-life.nu")?;
    assert!(
        cases.len() == 12,
        "the Nushell suite pins twelve plain sequence life cases, read {}",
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

/// WHEN a sequence block leaves an activation unpaired, nests two on one lane,
/// creates a name the block already declares, or names a destroyed lane, THEN THE
/// preview SHALL draw the verbatim source rather than a bar that never closes.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_sequence_life_unpaired_falls_back() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();
    let marker = "mermaid: unrendered — source follows";

    // -- Exec & Check
    for source in [
        "sequenceDiagram\n  A->>+B: x",
        "sequenceDiagram\n  A->>B: x\n  B-->>-A: y",
        "sequenceDiagram\n  A->>+B: x\n  A->>+B: y\n  B-->>-A: z",
        "sequenceDiagram\n  participant A\n  participant B\n  create B\n  A->>B: hi",
        "sequenceDiagram\n  A->>B: hi\n  destroy B\n  B->>A: bye",
        "sequenceDiagram\n  A->>B: hi\n  destroy B\n  A->>B: bye",
        "sequenceDiagram\n  A->>B: hi\n  destroy B\n  destroy B",
    ] {
        let card = preview_of(&mut engines, temp.path(), 80, source).await?;
        assert_eq!(card.lines().next(), Some(marker), "the card for `{source}`");
    }
    Ok(())
}

/// WHEN a standalone `activate` opens a bar no `deactivate` closes, closes one that
/// stands open nowhere, or opens a second bar on a lane already holding one, THEN
/// THE preview SHALL draw the verbatim source.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_sequence_standalone_activation_falls_back() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();
    let marker = "mermaid: unrendered — source follows";

    // -- Exec & Check
    for source in [
        "sequenceDiagram\n  participant A\n  participant B\n  A->>B: go\n  activate B",
        "sequenceDiagram\n  participant A\n  activate B\n  deactivate C",
        "sequenceDiagram\n  activate B\n  deactivate B\n  deactivate B",
        "sequenceDiagram\n  participant A\n  participant B\n  activate B\n  activate B\n  deactivate B",
        "sequenceDiagram\n  participant A\n  participant B\n  activate B\n  activate B",
    ] {
        let card = preview_of(&mut engines, temp.path(), 80, source).await?;
        assert_eq!(card.lines().next(), Some(marker), "the card for `{source}`");
    }
    Ok(())
}

/// WHEN a sequence block leaves an activation unpaired, nests two bars on one lane,
/// creates a name the block already declares or names a destroyed lane, THEN THE
/// card SHALL open with the fallback marker `sequence-life.nu` pins.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_sequence_life_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    let pins = assert_pins(&mut engines, temp.path(), "sequence-life.nu").await?;
    assert_eq!(pins, 7, "the case file pins seven fallback cards");
    Ok(())
}

// endregion: --- Tests
