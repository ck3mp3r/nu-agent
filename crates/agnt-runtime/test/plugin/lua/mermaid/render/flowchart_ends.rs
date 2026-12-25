//! The flowchart family's edge cases: the end glyph pairs, the dotted and thick
//! runs, the node lists, and the channel pairs the er card passes — every case the
//! Nushell suite pins in `flowchart-ends.nu`, `flowchart-dashed.nu`,
//! `flowchart-thick.nu`, `flowchart-lists.nu` and `ends-pairs.nu`.

use std::collections::HashMap;

use super::super::super::support::Result;
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case those five files pin in its plain shape, THEN
/// THE card SHALL be the card the Nushell suite expects, cell for cell, at the
/// case's own width: the circle, cross and bar ends, the dotted and thick runs, the
/// `&` node lists and the two-cell channel pairs.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_flowchart_edge_cases() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    for (file, count) in [
        ("flowchart-ends.nu", 26),
        ("flowchart-dashed.nu", 11),
        ("flowchart-thick.nu", 14),
        ("flowchart-lists.nu", 14),
    ] {
        let cases = cases_of(file)?;
        assert_eq!(
            cases.len(),
            count,
            "the case file `{file}` pins {count} cases"
        );
        for case in &cases {
            let card = card_of(&mut engines, temp.path(), case).await?;
            assert_case(&card, case);
        }
    }
    Ok(())
}

/// WHEN the Lua twin draws the second card, the inline source or the looped source
/// the ends and dashed cases pin, THEN THE card SHALL be the card each case pins:
/// the end forms behind a pipe label, the dot-inset glyph rows and the dotted
/// subgraph.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_flowchart_edge_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    for (file, count) in [
        ("flowchart-ends.nu", 19),
        ("flowchart-dashed.nu", 2),
        ("ends-pairs.nu", 2),
    ] {
        let pins = assert_pins(&mut engines, temp.path(), file).await?;
        assert_eq!(pins, count, "the case file `{file}` pins {count} cards");
    }
    Ok(())
}

// endregion: --- Tests
