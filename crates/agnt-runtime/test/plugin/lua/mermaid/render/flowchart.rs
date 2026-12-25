//! The flowchart family's golden cards: the chain, label, fan, cycle, direction,
//! grapheme and narrow-width cases of `flowchart-core.nu`, the rail, gutter-label
//! and split-chain cases of `flowchart.nu`, and the container cases of
//! `subgraph.nu`.

use std::collections::HashMap;

use super::super::super::support::Result;
use super::super::fixtures::{assert_rejection, mermaid_engine, refusal};
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case `flowchart-core.nu` pins, THEN THE card SHALL
/// be the card the Nushell suite expects, cell for cell, at the case's own width:
/// the layered chain, the labels, the fans, the cycle, the mirrored directions,
/// the family-emoji label and the narrow-width ladders.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_flowchart_core_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("flowchart-core.nu")?;
    assert!(
        cases.len() == 13,
        "the Nushell suite pins thirteen plain cases, read {}",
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

/// WHEN the Lua twin draws each case `flowchart.nu` pins, THEN THE card SHALL be
/// the card the Nushell suite expects: the rails that carry a rank-skip edge, the
/// gutter labels that take a row of their own, and the split chains.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_flowchart_rail_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("flowchart.nu")?;
    assert!(
        cases.len() == 23,
        "the Nushell suite pins twenty-three rail cases, read {}",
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

/// WHEN the Lua twin draws each case `subgraph.nu` pins, THEN THE card SHALL be
/// the card the Nushell suite expects: a container rides its layer as one walled
/// slot holding the card its members drew, in the direction it declares.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_subgraph_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("subgraph.nu")?;
    assert!(
        cases.len() == 13,
        "the Nushell suite pins thirteen container cases, read {}",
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

/// WHEN a flowchart case pins more than one card, names its source inline or loops
/// over a list of sources, THEN THE Lua twin SHALL draw each of those cards too, as
/// `flowchart-core.nu`, `flowchart.nu` and `subgraph.nu` pin them.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_flowchart_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    for (file, count) in [
        ("flowchart-core.nu", 2),
        ("flowchart.nu", 7),
        ("subgraph.nu", 24),
    ] {
        let pins = assert_pins(&mut engines, temp.path(), file).await?;
        assert_eq!(pins, count, "the case file `{file}` pins {count} cards");
    }
    Ok(())
}

/// WHEN a flowchart block connects a node to itself, THEN THE tool SHALL fail the
/// call with the three-line message `flowchart-core.nu` pins, naming the statement
/// and the physical line it was written on — a self-edge is never drawn.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_flowchart_self_edge_rejects() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec & Check
    for (source, three_lines) in [
        (
            "flowchart TB\n A --> A",
            "cannot render: flowchart TB\n  line 2: A --> A\n  why: the edge connects A to itself",
        ),
        (
            "flowchart TB\n A --> B\n A --> A --> B",
            "cannot render: flowchart TB\n  line 3: A --> A --> B\n  why: the edge connects A to itself",
        ),
    ] {
        let message = refusal(&engine, source).await?;
        assert_rejection(&message, three_lines);
    }
    Ok(())
}

// endregion: --- Tests
