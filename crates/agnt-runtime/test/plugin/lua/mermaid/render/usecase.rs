//! The usecase family's golden cards: the actors, the `systemBoundary` walls and
//! the edges the Nushell suite pins in `usecase.nu`.

use std::collections::HashMap;

use super::super::super::support::Result;
use super::super::fixtures::{assert_rejection, mermaid_engine, refusal};
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case `usecase.nu` pins, THEN THE card SHALL be
/// the card the Nushell suite expects, cell for cell, at the case's own width:
/// the actor boxes, the boundary walls and the labelled edge.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_usecase_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("usecase.nu")?;
    assert!(
        cases.len() == 4,
        "the Nushell suite pins four plain usecase cases, read {}",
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

/// WHEN a usecase header carries no direction word, THEN THE card SHALL be the card
/// the header with `TB` draws, as `usecase.nu` pins it.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_usecase_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    let pins = assert_pins(&mut engines, temp.path(), "usecase.nu").await?;
    assert_eq!(pins, 1, "the case file pins one default-direction card");
    Ok(())
}

/// WHEN a usecase block leaves a boundary open, names an actor whose text is
/// empty, or carries a statement the flow grammar rejects, THEN THE call SHALL
/// fail with the three-line message `usecase.nu` pins.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_usecase_rejects() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec & Check
    for (source, three_lines) in [
        (
            "usecase TB\n systemBoundary sys\n  a --> b",
            "cannot render: usecase TB\n  line 2: systemBoundary sys\n  why: systemBoundary never closed",
        ),
        (
            "usecase TB\n actor bob as \"\"\n bob --> x",
            "cannot render: usecase TB\n  line 2: actor bob as \"\"\n  why: not a recognizable usecase statement",
        ),
        (
            "usecase TB\n  A <---> B",
            "cannot render: usecase TB\n  line 2: A <---> B\n  why: not a recognizable usecase statement",
        ),
    ] {
        let message = refusal(&engine, source).await?;
        assert_rejection(&message, three_lines);
    }
    Ok(())
}

// endregion: --- Tests
