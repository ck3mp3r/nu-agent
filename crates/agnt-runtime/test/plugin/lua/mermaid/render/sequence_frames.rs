//! The sequence family's frame cards: the six frame kinds, the `else` and `and`
//! dividers, the nested walls and the columns a frame clears, as the Nushell suite
//! pins them in `sequence-frames.nu`.

use std::collections::HashMap;

use super::super::super::support::Result;
use super::super::fixtures::{assert_rejection, mermaid_engine, refusal};
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of, preview_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case `sequence-frames.nu` pins, THEN THE card SHALL
/// be the card the Nushell suite expects, cell for cell, at the case's own width:
/// the frame walls, their labels, the branch dividers and the nesting columns.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_sequence_frame_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("sequence-frames.nu")?;
    assert!(
        cases.len() == 12,
        "the Nushell suite pins twelve plain sequence frame cases, read {}",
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

/// WHEN a sequence block leaves a frame open, closes one that stands open nowhere,
/// or divides a frame whose form takes no divider, THEN THE preview SHALL draw the
/// verbatim source and the tool SHALL fail with the three-line message
/// `sequence-frames.nu` pins.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_sequence_frame_malformed() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;
    let mut engines = HashMap::new();
    let marker = "mermaid: unrendered — source follows";

    // -- Exec & Check
    for source in [
        "sequenceDiagram\n  A->>B: x\n  end",
        "sequenceDiagram\n  alt ok\n  A->>B: x",
        "sequenceDiagram\n  else no\n  A->>B: x",
        "sequenceDiagram\n  opt ok\n  else no\n  end",
    ] {
        let card = preview_of(&mut engines, temp.path(), 80, source).await?;
        assert_eq!(
            card,
            format!("{marker}\n{source}"),
            "the fallback card for `{source}`"
        );
    }
    let stray = refusal(&engine, "sequenceDiagram\n  A->>B: x\n  end").await?;
    let open = refusal(&engine, "sequenceDiagram\n  alt ok\n  A->>B: x").await?;
    let divided = refusal(&engine, "sequenceDiagram\n  opt ok\n  else no\n  end").await?;
    assert_rejection(
        &stray,
        "cannot render: sequenceDiagram\n  line 3: end\n  why: no frame is open here",
    );
    assert_rejection(
        &open,
        "cannot render: sequenceDiagram\n  line 2: alt ok\n  why: alt frame never closed",
    );
    assert_rejection(
        &divided,
        "cannot render: sequenceDiagram\n  line 3: else no\n  why: no opt frame is open here",
    );
    Ok(())
}

/// WHEN a sequence frame block stands outside the frame forms, THEN THE card SHALL
/// open with the fallback marker `sequence-frames.nu` pins, for every source it
/// loops over.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_sequence_frame_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    let pins = assert_pins(&mut engines, temp.path(), "sequence-frames.nu").await?;
    assert_eq!(pins, 4, "the case file pins four fallback cards");
    Ok(())
}

// endregion: --- Tests
