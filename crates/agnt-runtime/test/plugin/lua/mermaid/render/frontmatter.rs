//! The frontmatter shift: a leading YAML frontmatter block rides the source unread,
//! so the family reads the block from the first statement after its closing line,
//! and a reject still names the physical line the statement sits on. Every case
//! `frontmatter.nu` pins a card or a fallback for lives here; the file's tool and
//! reject cases live beside the tool's own.

use std::collections::HashMap;

use super::super::super::support::Result;
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of};

// region:    --- Tests

/// WHEN a block with no renderer sits under a leading frontmatter block, THEN THE
/// card SHALL be the verbatim fallback card `frontmatter.nu` pins: the source as it
/// arrived, frontmatter included.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_frontmatter_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("frontmatter.nu")?;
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

/// WHEN a flowchart, sequence or pie block sits under a leading frontmatter block,
/// THEN THE card SHALL be the card the same body without frontmatter draws, byte
/// for byte, as `frontmatter.nu` pins the three pairs.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_frontmatter_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    let pins = assert_pins(&mut engines, temp.path(), "frontmatter.nu").await?;
    assert_eq!(pins, 3, "the case file pins three card pairs");
    Ok(())
}

// endregion: --- Tests
