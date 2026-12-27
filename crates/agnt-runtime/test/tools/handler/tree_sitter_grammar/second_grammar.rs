//! The exclusion table and the declaration rule against a second grammar.
//!
//! The rust fixtures pin the table from one grammar. These pin it from a
//! grammar the field rule must handle without a rust-shaped assumption: a java
//! `enhanced_for_statement` opens a body and, when its grammar names the loop
//! variable, wears a definition's shape while declaring nothing. A host
//! without a compiled `java` grammar skips these tests, exactly as the rust
//! ones skip when it holds no `rust` grammar.

use super::*;

/// The second grammar's name, which is the library name, the `language` the
/// tools take, the parser directory the private environment stages, and the
/// fixture file's extension.
const JAVA: &str = "java";

/// `for (int item : items)` sits in a method body: the loop variable and the
/// loop block are a declaration's shape in expression position.
const EXPRESSION_SOURCE: &str = r#"class Loop {
    int sum(int[] items) {
        int total = 0;
        for (int item : items) {
            total += item;
        }
        return total;
    }
}
"#;

/// A class on rows 0-4 holding one method on rows 1-3.
const DECLARATION_SOURCE: &str = r#"class Widget {
    int render(int span) {
        return span;
    }
}
"#;

const WIDGET_TEXT_ONLY: &str = r#"class Widget {
    int render(int span) {
        return span;
    }
}"#;

const RENDER_TEXT_ONLY: &str = r#"int render(int span) {
        return span;
    }"#;

/// The loop declares nothing, so `definitions` holds the class and the method
/// and no entry for the loop or its variable.
#[tokio::test]
#[serial_test::serial]
async fn definitions_excludes_a_loop_in_expression_position() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install(JAVA)? else {
        return Ok(());
    };
    let (dir, path) = write_fixture(EXPRESSION_SOURCE, JAVA)?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec
    let found = AstTool::run(
        &serde_json::json!({"mode": "definitions", "path": path, "language": JAVA}),
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("definitions must succeed: {e:?}"))?;
    let found = tool_json(found)?;

    // -- Check
    let entries = definitions(&found)?;
    let names = entry_names(entries)?;
    assert_eq!(
        names,
        vec!["Loop", "sum"],
        "the loop must not be listed as a definition, and its variable is no entry"
    );
    assert_eq!(found["total"], 2, "only the class and the method declare");
    assert_eq!(entries[1]["header"], "int sum(int[] items)");
    Ok(())
}

/// The loop is no level, so the outline holds the class with the method under
/// it and nothing for the loop.
#[tokio::test]
#[serial_test::serial]
async fn outline_excludes_a_loop_in_expression_position() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install(JAVA)? else {
        return Ok(());
    };
    let (dir, path) = write_fixture(EXPRESSION_SOURCE, JAVA)?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec
    let outline = AstTool::run(
        &serde_json::json!({"mode": "outline", "path": path, "language": JAVA}),
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("outline must succeed: {e:?}"))?;
    let outline = tool_json(outline)?;

    // -- Check
    let entries = definitions(&outline)?;
    assert_eq!(entry_names(entries)?, vec!["Loop"]);
    assert_eq!(outline["total"], 2, "the total must count the method only");
    let methods = entry_children(&entries[0])?;
    assert_eq!(entry_names(methods)?, vec!["sum"]);
    assert_eq!(methods[0]["kind"], "method_declaration");
    assert!(
        entry_children(&methods[0])?.is_empty(),
        "the loop must not nest under the method"
    );
    Ok(())
}

/// Java's class and method declarations carry a name and a body, so both are
/// definitions with their node's position and a one-line declaration header.
#[tokio::test]
#[serial_test::serial]
async fn definitions_reports_declarations_with_positions() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install(JAVA)? else {
        return Ok(());
    };
    let (dir, path) = write_fixture(DECLARATION_SOURCE, JAVA)?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec
    let found = AstTool::run(
        &serde_json::json!({"mode": "definitions", "path": path, "language": JAVA}),
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("definitions must succeed: {e:?}"))?;
    let found = tool_json(found)?;

    // -- Check
    let entries = definitions(&found)?;
    assert_eq!(entry_names(entries)?, vec!["Widget", "render"]);
    assert_eq!(found["total"], 2);
    assert_eq!(entries[0]["kind"], "class_declaration");
    assert_eq!(entries[1]["kind"], "method_declaration");
    assert_eq!(
        entry_span(&entries[0])?,
        Span::of(DECLARATION_SOURCE, WIDGET_TEXT_ONLY)?,
        "the class entry must carry the class node's position"
    );
    assert_eq!(
        entry_span(&entries[1])?,
        Span::of(DECLARATION_SOURCE, RENDER_TEXT_ONLY)?,
        "the method entry must carry the method node's position"
    );
    assert_eq!(entries[0]["header"], "class Widget");
    assert_eq!(
        entries[1]["header"], "int render(int span)",
        "the method header must be the declaration text up to the body"
    );
    Ok(())
}

/// A java class is a container the rule recognises, so the method nests under
/// it and each entry carries its node's position.
#[tokio::test]
#[serial_test::serial]
async fn outline_reports_declarations_with_positions() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install(JAVA)? else {
        return Ok(());
    };
    let (dir, path) = write_fixture(DECLARATION_SOURCE, JAVA)?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec
    let outline = AstTool::run(
        &serde_json::json!({"mode": "outline", "path": path, "language": JAVA}),
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("outline must succeed: {e:?}"))?;
    let outline = tool_json(outline)?;

    // -- Check
    let entries = definitions(&outline)?;
    assert_eq!(entry_names(entries)?, vec!["Widget"]);
    assert_eq!(outline["total"], 2);
    assert_eq!(
        entry_span(&entries[0])?,
        Span::of(DECLARATION_SOURCE, WIDGET_TEXT_ONLY)?,
        "the class entry must carry the class node's position"
    );
    let methods = entry_children(&entries[0])?;
    assert_eq!(entry_names(methods)?, vec!["render"]);
    assert_eq!(
        entry_span(&methods[0])?,
        Span::of(DECLARATION_SOURCE, RENDER_TEXT_ONLY)?,
        "the method entry must carry the method node's position"
    );
    Ok(())
}
