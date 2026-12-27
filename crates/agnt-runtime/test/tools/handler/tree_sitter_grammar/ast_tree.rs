//! `ast_tree` grammar-backed tests.

use super::*;

/// `ast_tree` returns the full s-expression, and a bounded depth truncates it.
#[tokio::test]
#[serial_test::serial]
async fn ast_tree_end_to_end_against_a_compiled_grammar() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let (dir, path) = write_source()?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec
    let full = AstTreeTool::run(
        &serde_json::json!({"path": path, "language": "rust"}),
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("tree must succeed: {e:?}"))?;
    let shallow = AstTreeTool::run(
        &serde_json::json!({"path": path, "language": "rust", "max_depth": 1}),
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("tree must succeed: {e:?}"))?;
    let full = tool_json(full)?;
    let shallow = tool_json(shallow)?;

    // -- Check
    let tree = full["tree"].as_str().ok_or("tree string")?;
    assert!(tree.starts_with("(source_file"), "got: {tree}");
    assert!(tree.contains("function_item"), "got: {tree}");
    assert!(tree.contains("struct_item"), "got: {tree}");
    let shallow_tree = shallow["tree"].as_str().ok_or("tree string")?;
    assert!(
        shallow_tree.starts_with("(source_file ") && shallow_tree.ends_with(')'),
        "max_depth=1 must keep the root kind: {shallow_tree}"
    );
    let truncated_children: Vec<&str> = shallow_tree
        .trim_start_matches("(source_file ")
        .trim_end_matches(')')
        .split(' ')
        .collect();
    assert!(
        !truncated_children.is_empty() && truncated_children.iter().all(|child| *child == "..."),
        "max_depth=1 must truncate every child: {shallow_tree}"
    );
    Ok(())
}

/// `ast_tree` with a depth beyond the tree height renders every leaf: named
/// leaves as `(kind)`, anonymous leaves as their quoted source text, and each
/// child behind the field name its parent declares.
#[tokio::test]
#[serial_test::serial]
async fn ast_tree_with_a_deep_max_depth_renders_leaf_nodes() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let (dir, path) = write_source()?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec
    let deep = AstTreeTool::run(
        &serde_json::json!({"path": path, "language": "rust", "max_depth": 64}),
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("tree must succeed: {e:?}"))?;
    let deep = tool_json(deep)?;

    // -- Check
    let tree = deep["tree"].as_str().ok_or("tree string")?;
    assert!(
        tree.contains("(identifier)"),
        "a named leaf must render as (kind): {tree}"
    );
    assert!(
        tree.contains("\"fn\""),
        "an anonymous leaf must render as its quoted source text: {tree}"
    );
    assert!(
        tree.contains("name: (identifier)"),
        "a bounded dump must carry the parent's field label: {tree}"
    );
    assert!(
        !tree.contains("..."),
        "a depth beyond the tree height must not truncate: {tree}"
    );
    Ok(())
}

/// A depth beyond the tree height names the same node kinds as the full dump,
/// and it carries the field labels the full dump shows.
#[tokio::test]
#[serial_test::serial]
async fn ast_tree_bounded_dump_keeps_field_labels() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let (dir, path) = write_source()?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec
    let full = AstTreeTool::run(
        &serde_json::json!({"path": path, "language": "rust"}),
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("tree must succeed: {e:?}"))?;
    let bounded = AstTreeTool::run(
        &serde_json::json!({"path": path, "language": "rust", "max_depth": 64}),
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("tree must succeed: {e:?}"))?;
    let full = tool_json(full)?;
    let bounded = tool_json(bounded)?;

    // -- Check
    let full_tree = full["tree"].as_str().ok_or("tree string")?;
    let bounded_tree = bounded["tree"].as_str().ok_or("tree string")?;
    assert!(
        bounded_tree.contains("name: (identifier)"),
        "a bounded dump must carry the parent's field label: {bounded_tree}"
    );
    assert_eq!(
        node_kinds(bounded_tree),
        node_kinds(full_tree),
        "a depth beyond the tree height must name the same kinds as the full dump"
    );
    Ok(())
}

/// The node kinds a rendered s-expression names.
///
/// The full dump hides anonymous tokens and the bounded one shows them, so the
/// two strings differ in nodes and in closing parens; the kinds themselves are
/// the same. Reading the kinds as a set compares what both dumps name.
fn node_kinds(sexp: &str) -> std::collections::BTreeSet<&str> {
    sexp.split(' ')
        .filter_map(|token| token.strip_prefix('('))
        .map(|kind| kind.trim_end_matches(')'))
        .collect()
}
