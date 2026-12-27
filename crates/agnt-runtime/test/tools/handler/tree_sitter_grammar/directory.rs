//! The five row modes over a directory, against a compiled grammar.

use super::*;

/// Every row mode walks a directory and prefixes each result line with its
/// file, and the answer counts the parsed files.
#[tokio::test]
#[serial_test::serial]
async fn directory_walk_query_and_definitions() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("a.rs"), "fn alpha() {}\n")?;
    std::fs::write(dir.path().join("b.rs"), "fn beta() {}\n")?;
    std::fs::write(dir.path().join("c.txt"), "fn gamma() {}\n")?;
    std::fs::create_dir(dir.path().join("sub"))?;
    std::fs::write(dir.path().join("sub").join("d.rs"), "fn delta() {}\n")?;
    let root = dir.path().to_str().ok_or("temp path must be UTF-8")?;
    let stores = GrammarStores::default();
    let args = serde_json::json!({
        "mode": "query",
        "path": root,
        "language": "rust",
        "query": "(function_item name: (identifier) @fn-name)"
    });

    // -- Exec
    let output = AstTool::run(
        &args,
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("query must succeed: {e:?}"))?;
    let face = <AstTool as GrammarTool>::model_face(&args, output.as_content());
    let found = tool_json(output)?;

    // -- Check
    let matches = found["matches"].as_array().ok_or("matches array")?;
    assert_eq!(
        matches.len(),
        3,
        "the three .rs files carry a function each"
    );
    assert_eq!(found["files"], 3, "the walk parsed three files");
    assert_eq!(found["unreadable"], 0);
    assert_eq!(found["truncated"], false);
    let files: Vec<&str> = matches
        .iter()
        .filter_map(|entry| entry["captures"]["fn-name"]["file"].as_str())
        .collect();
    assert!(files.contains(&"a.rs"), "got {files:?}");
    assert!(files.contains(&"b.rs"), "got {files:?}");
    assert!(files.contains(&"sub/d.rs"), "got {files:?}");
    for line in ["a.rs:1:4:   fn-name: alpha", "b.rs:1:4:   fn-name: beta"] {
        assert!(
            face.contains(line),
            "the face must prefix the file, row and column: {face}"
        );
    }
    Ok(())
}

/// A file whose rows exceed the cap leaves `truncated` true even when the walk
/// ran out of files instead of stopping before one.
#[tokio::test]
#[serial_test::serial]
async fn directory_walk_reports_a_cap_crossed_inside_the_last_file() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("a.rs"), "fn alpha() {}\nfn beta() {}\n")?;
    let root = dir.path().to_str().ok_or("temp path must be UTF-8")?;
    let stores = GrammarStores::default();
    let args = serde_json::json!({
        "mode": "definitions",
        "path": root,
        "language": "rust",
        "max_matches": 1
    });

    // -- Exec
    let output = AstTool::run(
        &args,
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("definitions must succeed: {e:?}"))?;
    let found = tool_json(output)?;

    // -- Check
    let entries = definitions(&found)?;
    assert_eq!(entries.len(), 1, "the cap keeps one entry");
    assert_eq!(found["total"], 2, "the dropped row still counts");
    assert_eq!(found["files"], 1, "the single file parsed");
    assert_eq!(
        found["truncated"], true,
        "a cap crossed inside the last file must report truncation"
    );
    Ok(())
}

/// The global cap stops the walk and reports truncation.
#[tokio::test]
#[serial_test::serial]
async fn directory_walk_caps_the_global_total() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("a.rs"), "fn alpha() {}\n")?;
    std::fs::write(dir.path().join("b.rs"), "fn beta() {}\n")?;
    let root = dir.path().to_str().ok_or("temp path must be UTF-8")?;
    let stores = GrammarStores::default();
    let args = serde_json::json!({
        "mode": "definitions",
        "path": root,
        "language": "rust",
        "max_matches": 1
    });

    // -- Exec
    let output = AstTool::run(
        &args,
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("definitions must succeed: {e:?}"))?;
    let found = tool_json(output)?;

    // -- Check
    let entries = definitions(&found)?;
    assert_eq!(entries.len(), 1, "the cap keeps one entry");
    assert!(
        entries[0]["file"].is_string(),
        "a walk entry names its file"
    );
    assert_eq!(found["files"], 1, "the walk parsed one file before the cap");
    assert_eq!(found["truncated"], true);
    Ok(())
}
