//! The treeView family's golden cards: the box-drawing rows with their ancestor
//! rails, the two input modes and the rejects the Nushell suite pins in
//! `treeview.nu`.

use std::collections::HashMap;

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::super::support::Result;
use super::super::fixtures::{assert_rejection, mermaid_engine, refusal};
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of, preview_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case `treeview.nu` pins, THEN THE card SHALL be
/// the card the Nushell suite expects, cell for cell, at the case's own width: one
/// row per node, its ancestor rails and its `├─ ` or `└─ ` connector.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_treeview_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("treeview.nu")?;
    assert!(
        cases.len() == 8,
        "the Nushell suite pins eight plain treeview cases, read {}",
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

/// WHEN a box-drawing input carries a connector column whose ancestor cell is all
/// spaces, THEN THE row SHALL still nest under its ancestor; and a block whose
/// common indentation drops first SHALL draw the same card.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_treeview_space_prefixed_columns_and_block() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();
    let spaced = "treeView\nroot\n├── a\n    └── deep\n└── other";
    let block = "treeView-beta\n    root\n    ┣━━ src\n    ┃   ┗━━ index.ts\n    ┗━━ readme.md";
    let closed = "treeView\nroot\n└── a\n    ├── b\n    └── c";

    // -- Exec
    let card = preview_of(&mut engines, temp.path(), 80, spaced).await?;
    let indented = preview_of(&mut engines, temp.path(), 80, block).await?;
    let deep = preview_of(&mut engines, temp.path(), 80, closed).await?;

    // -- Check
    assert_eq!(
        card, "root\n├─ a\n│ └─ deep\n└─ other",
        "an all-blank ancestor cell still nests the row under its ancestor"
    );
    assert_eq!(
        indented, "root\n├─ src\n│ └─ index.ts\n└─ readme.md",
        "the heavy connectors read as the light ones and the common indentation drops"
    );
    assert_eq!(
        deep, "root\n└─ a\n  ├─ b\n  └─ c",
        "the rows redraw with the family's own connectors under their ancestor"
    );
    Ok(())
}

/// WHEN a label carries a `:::class` or an `icon(name)` suffix, THEN THE card
/// SHALL be the card the same labels without the suffixes draw.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_treeview_class_and_icon_suffixes_draw_nothing() -> Result<()>
{
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();
    let bare = "treeView\n root\n  app.ts\n  lib/\n   util.ts";
    let marked =
        "treeView\n root\n  app.ts :::highlight\n  lib/\n   util.ts icon(logos:react) :::cold";

    // -- Exec
    let plain = preview_of(&mut engines, temp.path(), 80, bare).await?;
    let suffixed = preview_of(&mut engines, temp.path(), 80, marked).await?;

    // -- Check
    assert_eq!(suffixed, plain, "the class and icon suffixes draw nothing");
    Ok(())
}

/// WHEN a treeView case draws the closed branch beside its space-prefixed twin and
/// the class and icon suffixes, THEN THE Lua twin SHALL draw the cards `treeview.nu`
/// pins for each of them.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_treeview_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    let pins = assert_pins(&mut engines, temp.path(), "treeview.nu").await?;
    assert_eq!(
        pins, 3,
        "the case file pins three cards the plain reader skips"
    );
    Ok(())
}

/// WHEN a node's label carries `:::` in the middle of its text rather than as a
/// trailing `:::class` suffix, THEN THE label SHALL draw as written.
///
/// The Nushell plugin walks back over a label's trailing class name and drops only
/// a suffix that reaches the end; the shipped suite pins the suffix at the end of a
/// label alone (`test_treeview_class_and_icon_suffixes_draw_nothing`), so the
/// middle-of-a-label spelling is pinned here as the same reading.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_treeview_inner_class_text_stays_literal() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();
    let source = "treeView\n root\n  x:::abc:::";

    // -- Exec
    let card = preview_of(&mut engines, temp.path(), 80, source).await?;

    // -- Check
    assert_eq!(card, "root\n└─ x:::abc:::");
    Ok(())
}

/// WHEN a node jumps more than one level, a label opens a foreign shape's
/// brackets, or the block declares no node at all, THEN THE call SHALL fail with
/// the three-line message `treeview.nu` pins.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_treeview_rejects() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec & Check
    for (source, three_lines) in [
        (
            "treeView\n root\n  a\n      b",
            "cannot render: treeView\n  line 4: b\n  why: the node b jumps more than one level",
        ),
        (
            "treeView\n ((circle))",
            "cannot render: treeView\n  line 2: ((circle))\n  why: not a recognizable treeView statement",
        ),
        (
            "treeView",
            "cannot render: treeView\n  line 1: treeView\n  why: no nodes declared",
        ),
    ] {
        let message = refusal(&engine, source).await?;
        assert_rejection(&message, three_lines);
    }
    Ok(())
}

/// WHEN the model calls the declared tool with either treeView header, THEN THE
/// call SHALL answer the render record.
#[tokio::test]
async fn test_plugin_lua_mermaid_tool_accepts_the_treeview_headers() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec & Check
    for token in ["treeView", "treeView-beta"] {
        let answer = engine
            .eval_command(
                "render_mermaid",
                json!({ "content": format!("{token}\n root\n  one\n   deep") }),
                EvalClass::Tool,
            )
            .await?;
        assert_eq!(answer, json!({ "result": "rendered" }));
    }
    Ok(())
}

// endregion: --- Tests
