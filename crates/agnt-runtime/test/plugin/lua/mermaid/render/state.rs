//! The state family's golden cards: the pseudo-states, transition labels, aliases,
//! fork and join bars, descriptions, composites and note rows the Nushell suite
//! pins in `state.nu`.

use std::collections::HashMap;

use super::super::super::support::Result;
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case `state.nu` pins, THEN THE card SHALL be the
/// card the Nushell suite expects, cell for cell, at the case's own width: the
/// `[*]` pseudo-states, the chain-convention connectors, the transition labels,
/// the bars, the descriptions, the composite scopes and the note rows.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_state_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("state.nu")?;
    assert!(
        cases.len() == 27,
        "the Nushell suite pins twenty-seven state cases, read {}",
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

/// WHEN a state case pins a second card, a renamed alias, a note row under its
/// leftward spelling or a block its grammar rejects, THEN THE Lua twin SHALL draw
/// the card `state.nu` pins for each of them.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_state_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    let pins = assert_pins(&mut engines, temp.path(), "state.nu").await?;
    assert_eq!(
        pins, 30,
        "the case file pins thirty cards the plain reader skips"
    );
    Ok(())
}

// endregion: --- Tests
