//! The field-shape row against a grammar whose declarations carry neither a
//! `name` nor a `body` field.
//!
//! A nix attribute binding declares a name through its `attrpath` child and
//! opens a body through its `expression` child, so the default name+body rule
//! never sees one. These fixtures pin the per-grammar field-shape row that names
//! a `binding`. A host without a compiled `nix` grammar skips them, exactly as
//! the rust ones skip when it holds no `rust` grammar.

use super::*;

/// The grammar's name: the library name, the `language` the tools take, the
/// parser directory the private environment stages, and the fixture's
/// extension.
const NIX: &str = "nix";

/// Two attribute bindings in one attribute set.
const BINDINGS_SOURCE: &str = r#"{ x = 41; greet = "hello"; }
"#;

const X_TEXT: &str = "x = 41;";
const GREET_TEXT: &str = r#"greet = "hello";"#;

/// A binding declares through its `attrpath` and `expression` fields, so both
/// bindings report their attribute name and carry their node's position and a
/// one-line declaration header.
#[tokio::test]
#[serial_test::serial]
async fn definitions_reports_bindings_through_the_field_shape_row() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install(NIX)? else {
        return Ok(());
    };
    let (dir, path) = write_fixture(BINDINGS_SOURCE, NIX)?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec
    let found = AstTool::run(
        &serde_json::json!({"mode": "definitions", "path": path, "language": NIX}),
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("definitions must succeed: {e:?}"))?;
    let found = tool_json(found)?;

    // -- Check
    let entries = definitions(&found)?;
    assert_eq!(
        entry_names(entries)?,
        vec!["x", "greet"],
        "each binding must report the text of its attrpath"
    );
    assert_eq!(found["total"], 2, "both bindings declare");
    assert_eq!(entries[0]["kind"], "binding");
    assert_eq!(entries[1]["kind"], "binding");
    assert_eq!(
        entry_span(&entries[0])?,
        Span::of(BINDINGS_SOURCE, X_TEXT)?,
        "the entry must carry the binding node's position"
    );
    assert_eq!(
        entry_span(&entries[1])?,
        Span::of(BINDINGS_SOURCE, GREET_TEXT)?,
        "the entry must carry the binding node's position"
    );
    assert_eq!(
        entries[0]["header"], "x =",
        "the header must be the declaration text up to the body"
    );
    assert_eq!(entries[1]["header"], "greet =");
    Ok(())
}

/// Both bindings sit at the top level of the attribute set, so the outline
/// lists them as siblings, each carrying its node's position.
#[tokio::test]
#[serial_test::serial]
async fn outline_reports_bindings_through_the_field_shape_row() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install(NIX)? else {
        return Ok(());
    };
    let (dir, path) = write_fixture(BINDINGS_SOURCE, NIX)?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec
    let outline = AstTool::run(
        &serde_json::json!({"mode": "outline", "path": path, "language": NIX}),
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("outline must succeed: {e:?}"))?;
    let outline = tool_json(outline)?;

    // -- Check
    let entries = definitions(&outline)?;
    assert_eq!(entry_names(entries)?, vec!["x", "greet"]);
    assert_eq!(outline["total"], 2);
    assert_eq!(
        entry_span(&entries[0])?,
        Span::of(BINDINGS_SOURCE, X_TEXT)?,
        "the entry must carry the binding node's position"
    );
    assert_eq!(
        entry_span(&entries[1])?,
        Span::of(BINDINGS_SOURCE, GREET_TEXT)?,
        "the entry must carry the binding node's position"
    );
    for entry in entries {
        assert!(
            entry_children(entry)?.is_empty(),
            "a binding declares no nested definition"
        );
    }
    Ok(())
}
