//! The architecture family's golden cards: the groups, services, junctions and
//! side-lettered edges the Nushell suite pins in `architecture.nu`.

use std::collections::HashMap;

use super::super::super::support::Result;
use super::super::fixtures::{assert_rejection, mermaid_engine, refusal};
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case `architecture.nu` pins, THEN THE card SHALL
/// be the card the Nushell suite expects, cell for cell, at the case's own
/// width: the container walls and titles, the service boxes and the edges whose
/// side letters drop.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_architecture_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("architecture.nu")?;
    assert!(
        cases.len() == 4,
        "the Nushell suite pins four plain architecture cases, read {}",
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

/// WHEN an architecture case draws a reversed head and its short header spelling,
/// THEN THE cards SHALL be the cards `architecture.nu` pins: the flowchart's own
/// `<--` card, byte for byte, under both header tokens.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_architecture_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    let pins = assert_pins(&mut engines, temp.path(), "architecture.nu").await?;
    assert_eq!(pins, 2, "the case file pins two reversed-head cards");
    Ok(())
}

/// WHEN an architecture block names a group it never declares, declares a group
/// twice, nests a group inside itself, or carries a statement the vocabulary does
/// not name, THEN THE call SHALL fail with the three-line message
/// `architecture.nu` pins.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_architecture_rejects() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec & Check
    for (source, three_lines) in [
        (
            "architecture-beta\n service db[Database] in api\n db:L -- R:s",
            "cannot render: architecture-beta\n  line 2: service db[Database] in api\n  why: the group api is not declared",
        ),
        (
            "architecture-beta\n group api\n group api\n service db in api",
            "cannot render: architecture-beta\n  line 3: group api\n  why: the group api is declared twice",
        ),
        (
            "architecture-beta\n group a in a",
            "cannot render: architecture-beta\n  line 2: group a in a\n  why: the group a is nested inside itself",
        ),
        (
            "architecture-beta\n group a in b\n group b in a",
            "cannot render: architecture-beta\n  line 2: group a in b\n  why: the group a is nested inside itself",
        ),
        (
            "architecture-beta\n service db[Database]\n service s[Server]\n db -- s",
            "cannot render: architecture-beta\n  line 4: db -- s\n  why: not a recognizable architecture-beta statement",
        ),
        (
            "architecture-beta\n service db(database[Database]\n db:L -- R:s",
            "cannot render: architecture-beta\n  line 2: service db(database[Database]\n  why: not a recognizable architecture-beta statement",
        ),
    ] {
        let message = refusal(&engine, source).await?;
        assert_rejection(&message, three_lines);
    }
    Ok(())
}

// endregion: --- Tests
