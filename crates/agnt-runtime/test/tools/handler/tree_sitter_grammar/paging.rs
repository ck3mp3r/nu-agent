//! Paging over the five row modes: skip, take, exact totals, and the page range.

use super::*;

/// Four declarations; `beta`, `gamma`, and `delta` each call `alpha`, so refs
/// finds four `alpha` occurrences too.
const PAGING_SOURCE: &str = r#"fn alpha() {}
fn beta() {
    alpha();
}
fn gamma() {
    alpha();
}
fn delta() {
    alpha();
}
"#;

/// Two pages of two, and the full sequence, hold the same rows in order for
/// every row mode; offset 0 equals an omitted offset, and the legacy
/// `max_matches` name equals `limit`.
#[tokio::test]
#[serial_test::serial]
async fn paging_pages_concatenate_for_every_row_mode() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let (dir, path) = write_fixture(PAGING_SOURCE, "rs")?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec & Check
    for mode in ["query", "refs", "nodes", "outline", "definitions"] {
        let full = run_mode(mode, path, None, &stores, dir.path())?;
        let page0 = run_mode(mode, path, Some((0, 2)), &stores, dir.path())?;
        let page1 = run_mode(mode, path, Some((2, 2)), &stores, dir.path())?;
        let capped = run_mode_legacy(mode, path, 2, &stores, dir.path())?;

        let full_rows = rows(mode, &full)?;
        let page0_rows = rows(mode, &page0)?;
        let page1_rows = rows(mode, &page1)?;

        assert_eq!(full_rows.len(), 4, "case {mode}: four rows");
        assert_eq!(page0_rows, full_rows[..2], "case {mode}: page 0");
        assert_eq!(page1_rows, full_rows[2..], "case {mode}: page 1");
        assert_eq!(rows(mode, &capped)?, page0_rows, "case {mode}: alias");

        let total_key = total_key(mode);
        assert_eq!(page0[total_key], 4, "case {mode}: exact total on page 0");
        assert_eq!(page1[total_key], 4, "case {mode}: exact total on page 1");
        assert_eq!(page0["offset"], 0);
        assert_eq!(page0["limit"], 2);
        assert_eq!(page0["truncated"], true, "case {mode}: page 0 continues");
        assert_eq!(page1["truncated"], false, "case {mode}: page 1 ends");
        assert!(
            capped.get("offset").is_none(),
            "case {mode}: the legacy regime names no page"
        );
    }
    Ok(())
}

/// An offset past the sequence is a valid end probe: no rows, the exact total,
/// and no truncation.
#[tokio::test]
#[serial_test::serial]
async fn paging_past_the_end_is_an_empty_page() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let (dir, path) = write_fixture(PAGING_SOURCE, "rs")?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec
    let args = serde_json::json!({
        "mode": "definitions",
        "path": path,
        "language": "rust",
        "offset": 100
    });
    let output = AstTool::run(
        &args,
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("definitions must succeed: {e:?}"))?;
    let face = <AstTool as GrammarTool>::model_face(&args, output.as_content());
    let found = tool_json(output)?;

    // -- Check
    assert_eq!(found["definitions"].as_array().map(Vec::len), Some(0));
    assert_eq!(found["total"], 4);
    assert_eq!(found["truncated"], false);
    assert_eq!(face, "definitions 0 of 4");
    Ok(())
}

/// A page whose parent falls outside it keeps the entry's depth indent.
#[tokio::test]
#[serial_test::serial]
async fn paging_an_outline_keeps_the_orphaned_entry_depth() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let (dir, path) = write_fixture("mod outer {\n    fn inner() {}\n}\n\nfn top() {}\n", "rs")?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();
    let args = serde_json::json!({
        "mode": "outline",
        "path": path,
        "language": "rust",
        "offset": 1,
        "limit": 1
    });

    // -- Exec
    let output = AstTool::run(
        &args,
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("outline must succeed: {e:?}"))?;
    let face = <AstTool as GrammarTool>::model_face(&args, output.as_content());
    let found = tool_json(output)?;

    // -- Check
    let entries = definitions(&found)?;
    assert_eq!(entries.len(), 1, "the page holds the nested entry alone");
    assert_eq!(entries[0]["name"], "inner");
    assert_eq!(entries[0]["depth"], 1, "the orphaned entry keeps its depth");
    assert_eq!(found["total"], 3);
    assert!(
        face.starts_with("    function_item inner @"),
        "the orphan indents at its original depth: {face}"
    );
    Ok(())
}

/// A page offset near `usize::MAX` does not overflow: the flat and the nested
/// sequences both answer an empty end probe.
#[tokio::test]
#[serial_test::serial]
async fn paging_at_the_max_offset_is_an_empty_page() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let (dir, path) = write_fixture(PAGING_SOURCE, "rs")?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec & Check
    for mode in ["definitions", "outline"] {
        let mut args = mode_args(mode, path)?;
        args["offset"] = serde_json::json!(usize::MAX - 1);
        args["limit"] = serde_json::json!(10);
        let output = AstTool::run(
            &args,
            dir.path(),
            &CancelProbe::new(&CancelTx::new("test", 8)),
            &stores,
        )
        .map_err(|e| format!("case {mode}: the call must succeed: {e:?}"))?;
        let found = tool_json(output)?;

        assert_eq!(rows(mode, &found)?.len(), 0, "case {mode}: empty page");
        assert_eq!(found["total"], 4, "case {mode}: total");
        assert_eq!(found["truncated"], false, "case {mode}: no continuation");
    }
    Ok(())
}

// region:    --- Support

/// One row mode's answer for one page, or for the whole sequence when `page`
/// is `None`.
fn run_mode(
    mode: &str,
    path: &str,
    page: Option<(usize, usize)>,
    stores: &GrammarStores,
    cwd: &std::path::Path,
) -> Result<serde_json::Value> {
    let mut args = mode_args(mode, path)?;
    if let Some((offset, limit)) = page {
        args["offset"] = serde_json::json!(offset);
        args["limit"] = serde_json::json!(limit);
    }
    run(args, stores, cwd)
}

/// One row mode's answer under the legacy `max_matches` name.
fn run_mode_legacy(
    mode: &str,
    path: &str,
    limit: usize,
    stores: &GrammarStores,
    cwd: &std::path::Path,
) -> Result<serde_json::Value> {
    let mut args = mode_args(mode, path)?;
    args["max_matches"] = serde_json::json!(limit);
    run(args, stores, cwd)
}

fn run(
    args: serde_json::Value,
    stores: &GrammarStores,
    cwd: &std::path::Path,
) -> Result<serde_json::Value> {
    let output = AstTool::run(
        &args,
        cwd,
        &CancelProbe::new(&CancelTx::new("test", 8)),
        stores,
    )
    .map_err(|e| format!("the call must succeed: {e:?}"))?;
    tool_json(output)
}

/// The arguments one row mode needs, before any paging field.
fn mode_args(mode: &str, path: &str) -> Result<serde_json::Value> {
    let args = match mode {
        "query" => serde_json::json!({
            "mode": "query",
            "path": path,
            "language": "rust",
            "query": "(function_item name: (identifier) @fn-name)"
        }),
        "refs" => serde_json::json!({
            "mode": "refs",
            "path": path,
            "language": "rust",
            "name": "alpha"
        }),
        "nodes" => serde_json::json!({
            "mode": "nodes",
            "path": path,
            "language": "rust",
            "node_type": "function_item"
        }),
        "outline" => serde_json::json!({"mode": "outline", "path": path, "language": "rust"}),
        "definitions" => {
            serde_json::json!({"mode": "definitions", "path": path, "language": "rust"})
        }
        other => return Err(format!("unknown mode '{other}'").into()),
    };
    Ok(args)
}

/// One identity per row, comparable across pages.
fn rows(mode: &str, found: &serde_json::Value) -> Result<Vec<serde_json::Value>> {
    let list = match mode {
        "query" | "refs" => found["matches"].as_array(),
        "nodes" => found["nodes"].as_array(),
        _ => found["definitions"].as_array(),
    }
    .ok_or("the answer must carry its row list")?;
    let rows = list
        .iter()
        .map(|entry| match mode {
            "query" => entry["captures"]["fn-name"]["text"].clone(),
            "refs" => entry["captures"]["name"]["start_row"].clone(),
            "nodes" => entry["start_row"].clone(),
            _ => entry["name"].clone(),
        })
        .collect();
    Ok(rows)
}

/// The payload key that carries the exact total for this mode.
fn total_key(mode: &str) -> &'static str {
    match mode {
        "query" | "refs" => "total_matches",
        _ => "total",
    }
}

// endregion: --- Support
