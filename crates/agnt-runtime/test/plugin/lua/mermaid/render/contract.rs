//! The render core's own cards: the width the host publishes, the short family
//! headers, and the fallback every undrawable source takes, as the Nushell suite
//! pins them in `contract.nu`. The file's tool records and three-line rejects live
//! beside the tool's own, in `tool.rs`.

use std::collections::HashMap;

use super::super::super::support::Result;
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of};

// region:    --- Tests

/// WHEN a block stands behind a leading blank line, THEN THE card SHALL be the card
/// `contract.nu` pins: the shift draws nothing into the picture.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_contract_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("contract.nu")?;
    assert_eq!(cases.len(), 1, "the case file pins one plain card");
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    for case in &cases {
        let card = card_of(&mut engines, temp.path(), case).await?;
        assert_case(&card, case);
    }
    Ok(())
}

/// WHEN a source is drawn at a width of zero, or under the short `stateDiagram`
/// header, THEN THE card SHALL be the card `contract.nu` pins: the default width's
/// card, and the byte-identical `-v2` card.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_contract_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    let pins = assert_pins(&mut engines, temp.path(), "contract.nu").await?;
    assert_eq!(pins, 4, "the case file pins four cards");
    Ok(())
}

// endregion: --- Tests
