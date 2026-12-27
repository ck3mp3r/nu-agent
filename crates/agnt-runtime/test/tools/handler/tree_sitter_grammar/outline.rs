//! `ast` outline mode, grammar-backed tests.

use super::*;

/// A struct on rows 0-2 and a function on rows 4-6: positions a reader can
/// count, so an entry that lost its position fails here.
const POSITIONS_SOURCE: &str = r#"struct Point {
    x: i32,
}

fn origin() -> i32 {
    1
}
"#;

const POINT_TEXT: &str = r#"struct Point {
    x: i32,
}"#;

const ORIGIN_TEXT: &str = r#"fn origin() -> i32 {
    1
}"#;

/// An `impl` block declares no name, so the rule reads it as no definition:
/// its method must land beside the struct, not under the block.
const CONTAINER_SOURCE: &str = r#"struct Foo {
    x: i32,
}

impl Foo {
    fn bar(&self) -> i32 {
        self.x
    }
}
"#;

/// The trait's `fn handle` is a declaration with no body, the impl's
/// `fn handle` has one.
const BODY_GATE_SOURCE: &str = r#"trait Handler {
    fn handle(&self, msg: &str);
}

impl Handler for Config {
    fn handle(&self, msg: &str) {
        println!("{}", msg);
    }
}

struct Config {
    name: String,
}
"#;

/// `Point { x: 1 }` sits in expression position inside `origin`, so it declares
/// nothing: a struct expression carries a name and braces, which is the shape
/// the rule reads, and is still no definition.
const STRUCT_EXPRESSION_SOURCE: &str = r#"struct Point {
    x: i32,
}

fn origin() -> Point {
    let p = Point { x: 1 };
    p
}
"#;

/// Every outline entry carries its node's position.
#[tokio::test]
#[serial_test::serial]
async fn outline_entries_carry_positions() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let (dir, path) = write_fixture(POSITIONS_SOURCE, "rs")?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec
    let outline = AstTool::run(
        &serde_json::json!({"mode": "outline", "path": path, "language": "rust"}),
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("outline must succeed: {e:?}"))?;
    let outline = tool_json(outline)?;

    // -- Check
    let entries = definitions(&outline)?;
    assert_eq!(entry_names(entries)?, vec!["Point", "origin"]);
    assert_eq!(outline["total"], 2);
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

/// A container the rule does not recognise declares no level: its members
/// attach to the nearest named ancestor, and the container is no entry.
#[tokio::test]
#[serial_test::serial]
async fn outline_descends_through_an_unnamed_container() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let (dir, path) = write_fixture(CONTAINER_SOURCE, "rs")?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec
    let outline = AstTool::run(
        &serde_json::json!({"mode": "outline", "path": path, "language": "rust"}),
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("outline must succeed: {e:?}"))?;
    let outline = tool_json(outline)?;

    // -- Check
    let entries = definitions(&outline)?;
    assert_eq!(
        entry_names(entries)?,
        vec!["Foo", "bar"],
        "the impl method must land beside the struct, and the impl block is no entry"
    );
    assert_eq!(outline["total"], 2);
    assert_eq!(entries[0]["kind"], "struct_item");
    assert_eq!(entries[1]["kind"], "function_item");
    assert!(
        entry_children(&entries[0])?.is_empty(),
        "the impl method must not nest under the struct"
    );
    Ok(())
}

/// A declaration without a body is no definition, so only the impl's method is
/// listed.
#[tokio::test]
#[serial_test::serial]
async fn outline_excludes_a_declaration_without_a_body() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let (dir, path) = write_fixture(BODY_GATE_SOURCE, "rs")?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec
    let outline = AstTool::run(
        &serde_json::json!({"mode": "outline", "path": path, "language": "rust"}),
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("outline must succeed: {e:?}"))?;
    let outline = tool_json(outline)?;

    // -- Check
    let entries = definitions(&outline)?;
    assert_eq!(
        entry_names(entries)?,
        vec!["Handler", "handle", "Config"],
        "the trait's bodyless declaration must not be listed"
    );
    assert_eq!(outline["total"], 3);
    assert_eq!(
        entries[1]["kind"], "function_item",
        "the listed handle must be the impl's method, not the trait's declaration"
    );
    assert!(
        entry_children(&entries[0])?.is_empty(),
        "the trait's bodyless declaration must not nest under the trait"
    );
    Ok(())
}

/// A struct expression declares no name, so the outline holds the struct and
/// the function, and no entry for `Point { x: 1 }` in expression position.
#[tokio::test]
#[serial_test::serial]
async fn outline_excludes_a_struct_expression() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let (dir, path) = write_fixture(STRUCT_EXPRESSION_SOURCE, "rs")?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec
    let outline = AstTool::run(
        &serde_json::json!({"mode": "outline", "path": path, "language": "rust"}),
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("outline must succeed: {e:?}"))?;
    let outline = tool_json(outline)?;

    // -- Check
    let entries = definitions(&outline)?;
    assert_eq!(
        entry_names(entries)?,
        vec!["Point", "origin"],
        "the struct expression must not be listed as a definition"
    );
    assert_eq!(outline["total"], 2);
    Ok(())
}

/// `outer` nests `inner`, and `top` follows: three entries across two levels.
const NESTED_SOURCE: &str = r#"mod outer {
    fn inner() {}
}

fn top() {}
"#;

/// The cap counts entries across nesting levels: a cap of one keeps `outer`
/// alone with no children, a cap of two keeps `outer` with `inner` under it.
#[tokio::test]
#[serial_test::serial]
async fn outline_caps_entries_across_nesting_levels() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let (dir, path) = write_fixture(NESTED_SOURCE, "rs")?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();
    let cases = [
        (1, "  mod_item outer @ 1:1\n3 definitions, truncated"),
        (
            2,
            "  mod_item outer @ 1:1\n    function_item inner @ 2:5\n3 definitions, truncated",
        ),
    ];

    // -- Exec & Check
    for (cap, expected_face) in cases {
        let args = serde_json::json!({
            "mode": "outline",
            "path": path,
            "language": "rust",
            "max_matches": cap
        });
        let output = AstTool::run(
            &args,
            dir.path(),
            &CancelProbe::new(&CancelTx::new("test", 8)),
            &stores,
        )
        .map_err(|e| format!("outline must succeed: {e:?}"))?;
        let face = <AstTool as GrammarTool>::model_face(&args, output.as_content());
        let found = tool_json(output)?;
        let entries = definitions(&found)?;
        assert_eq!(
            entry_names(entries)?,
            vec!["outer"],
            "case cap {cap}: the first entry stays and the last is cut"
        );
        assert_eq!(found["total"], 3, "case cap {cap}: total");
        assert_eq!(found["truncated"], true, "case cap {cap}: truncated");
        assert_eq!(face, expected_face, "case cap {cap}: face");
    }
    Ok(())
}
