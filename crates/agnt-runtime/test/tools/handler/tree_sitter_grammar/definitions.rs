//! `ast` definitions mode, grammar-backed tests.

use super::*;

/// A struct on rows 0-2 and a multi-line function on rows 4-8.
const POSITIONS_SOURCE: &str = r#"struct Point {
    x: i32,
}

fn origin(
    x: i32,
) -> i32 {
    x
}
"#;

const POINT_TEXT: &str = r#"struct Point {
    x: i32,
}"#;

const ORIGIN_TEXT: &str = r#"fn origin(
    x: i32,
) -> i32 {
    x
}"#;

/// The method sits in an `impl` block: a container with no `name` field, so it
/// is no definition and its method is listed on its own.
const CONTAINER_SOURCE: &str = r#"struct Foo {
    x: i32,
}

impl Foo {
    fn bar(&self) -> i32 {
        self.x
    }
}
"#;

/// `Point { x: 1 }` sits in expression position inside `origin`: a struct
/// expression carries a name and braces, which is the shape the rule reads, and
/// is still no definition, so it has no signature to report.
const STRUCT_EXPRESSION_SOURCE: &str = r#"struct Point {
    x: i32,
}

fn origin() -> Point {
    let p = Point { x: 1 };
    p
}
"#;

/// Every definition entry carries its node's position, through the entry
/// helper both modes share.
#[tokio::test]
#[serial_test::serial]
async fn definitions_entries_carry_positions() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let (dir, path) = write_fixture(POSITIONS_SOURCE, "rs")?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec
    let found = AstTool::run(
        &serde_json::json!({"mode": "definitions", "path": path, "language": "rust"}),
        dir.path(),
        &CancelTx::new("test", 8),
        &stores,
    )
    .await
    .map_err(|e| format!("definitions must succeed: {e:?}"))?;
    let found = tool_json(found)?;

    // -- Check
    let entries = definitions(&found)?;
    assert_eq!(entry_names(entries)?, vec!["Point", "origin"]);
    assert_eq!(found["total"], 2);
    assert_eq!(
        entry_span(&entries[0])?,
        Span::of(POSITIONS_SOURCE, POINT_TEXT)?,
        "the struct entry must carry the struct node's position"
    );
    assert_eq!(
        entry_span(&entries[1])?,
        Span::of(POSITIONS_SOURCE, ORIGIN_TEXT)?,
        "the function entry must carry the function node's position"
    );
    Ok(())
}

/// A signature is the declaration text up to the body with every run of
/// whitespace collapsed, so a multi-line signature stays one line.
#[tokio::test]
#[serial_test::serial]
async fn definitions_signatures_collapse_to_one_line() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let (dir, path) = write_fixture(POSITIONS_SOURCE, "rs")?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec
    let found = AstTool::run(
        &serde_json::json!({"mode": "definitions", "path": path, "language": "rust"}),
        dir.path(),
        &CancelTx::new("test", 8),
        &stores,
    )
    .await
    .map_err(|e| format!("definitions must succeed: {e:?}"))?;
    let found = tool_json(found)?;

    // -- Check
    let entries = definitions(&found)?;
    assert_eq!(entries[0]["signature"], "struct Point");
    assert_eq!(
        entries[1]["signature"], "fn origin( x: i32, ) -> i32",
        "the declaration text must collapse to one line"
    );
    Ok(())
}

/// The impl's method is a definition the shared entry helper serves, signature
/// included, and the impl block that holds it is not.
#[tokio::test]
#[serial_test::serial]
async fn definitions_lists_the_impl_method_with_its_signature() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let (dir, path) = write_fixture(CONTAINER_SOURCE, "rs")?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec
    let found = AstTool::run(
        &serde_json::json!({"mode": "definitions", "path": path, "language": "rust"}),
        dir.path(),
        &CancelTx::new("test", 8),
        &stores,
    )
    .await
    .map_err(|e| format!("definitions must succeed: {e:?}"))?;
    let found = tool_json(found)?;

    // -- Check
    let entries = definitions(&found)?;
    assert_eq!(entry_names(entries)?, vec!["Foo", "bar"]);
    assert_eq!(found["total"], 2);
    assert_eq!(entries[1]["signature"], "fn bar(&self) -> i32");
    assert_eq!(
        entry_span(&entries[1])?,
        Span::of(
            CONTAINER_SOURCE,
            r#"fn bar(&self) -> i32 {
        self.x
    }"#
        )?,
        "the impl method entry must carry its node's position"
    );
    Ok(())
}

/// A struct expression declares no name, so `definitions` holds the struct and
/// the function with their signatures, and no entry for `Point { x: 1 }`.
#[tokio::test]
#[serial_test::serial]
async fn definitions_excludes_a_struct_expression() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let (dir, path) = write_fixture(STRUCT_EXPRESSION_SOURCE, "rs")?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec
    let found = AstTool::run(
        &serde_json::json!({"mode": "definitions", "path": path, "language": "rust"}),
        dir.path(),
        &CancelTx::new("test", 8),
        &stores,
    )
    .await
    .map_err(|e| format!("definitions must succeed: {e:?}"))?;
    let found = tool_json(found)?;

    // -- Check
    let entries = definitions(&found)?;
    assert_eq!(
        entry_names(entries)?,
        vec!["Point", "origin"],
        "the struct expression must not be listed as a definition"
    );
    assert_eq!(found["total"], 2);
    assert_eq!(entries[1]["signature"], "fn origin() -> Point");
    Ok(())
}
