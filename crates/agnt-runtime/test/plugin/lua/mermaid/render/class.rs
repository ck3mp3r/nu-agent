//! The class family's golden cards: the class boxes with member rows, the relation
//! separators, the folded cardinalities, the notes and the namespace walls the
//! Nushell suite pins in `class.nu`.

use std::collections::HashMap;

use super::super::super::support::Result;
use super::super::fixtures::{assert_rejection, mermaid_engine, refusal};
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of, first_case_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case `class.nu` pins, THEN THE card SHALL be the
/// card the Nushell suite expects, cell for cell, at the case's own width: the
/// member rows, the notes, the generic text and the namespace walls.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_class_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("class.nu")?;
    assert!(
        cases.len() == 6,
        "the Nushell suite pins six plain class cases, read {}",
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

/// WHEN the Lua twin draws the cardinality case `class.nu` pins, THEN THE card
/// SHALL be the card the Nushell suite expects: the two cardinality strings fold
/// into the edge label joined by `·`.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_class_cardinality_case() -> Result<()> {
    // -- Setup & Fixtures
    let case = first_case_of("class.nu", "test_class_cardinalities_fold_into_the_label")?;
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec
    let card = card_of(&mut engines, temp.path(), &case).await?;

    // -- Check
    assert_case(&card, &case);
    Ok(())
}

/// WHEN a class case loops over the relation separators, draws the written
/// cardinality, reads the `-v2` header or nests a note inside a namespace, THEN THE
/// Lua twin SHALL draw the card `class.nu` pins for each of them.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_class_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    let pins = assert_pins(&mut engines, temp.path(), "class.nu").await?;
    assert_eq!(
        pins, 18,
        "the case file pins eighteen cards the plain reader skips"
    );
    Ok(())
}

/// WHEN a class block leaves a body or a namespace open, carries a statement the
/// vocabulary does not name, or relates a class to itself, THEN THE call SHALL
/// fail with the three-line message `class.nu` pins.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_class_rejects() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec & Check
    for (source, three_lines) in [
        (
            "classDiagram\n class Foo {\n  +attr",
            "cannot render: classDiagram\n  line 2: class Foo {\n  why: class body never closed",
        ),
        (
            "classDiagram\n }",
            "cannot render: classDiagram\n  line 2: }\n  why: no class body to close",
        ),
        (
            "classDiagram\n +attr",
            "cannot render: classDiagram\n  line 2: +attr\n  why: not a recognizable classDiagram statement",
        ),
        (
            "classDiagram\n A ~> B",
            "cannot render: classDiagram\n  line 2: A ~> B\n  why: not a recognizable classDiagram statement",
        ),
        (
            "classDiagram\n namespace Ns {\n  widget x\n }",
            "cannot render: classDiagram\n  line 3: widget x\n  why: not a recognizable classDiagram statement",
        ),
        (
            "classDiagram\n namespace Ns {\n  class A",
            "cannot render: classDiagram\n  line 2: namespace Ns {\n  why: namespace never closed",
        ),
        (
            "classDiagram\n A --> A",
            "cannot render: classDiagram\n  line 2: A --> A\n  why: the edge connects A to itself",
        ),
    ] {
        let message = refusal(&engine, source).await?;
        assert_rejection(&message, three_lines);
    }
    Ok(())
}

// endregion: --- Tests
