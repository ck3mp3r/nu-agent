//! `ast_refs` grammar-backed test.

use super::*;

/// `ast_refs` finds every identifier occurrence of a name and reports
/// truncation; its face lists each occurrence with no pattern head.
#[tokio::test]
#[serial_test::serial]
async fn ast_refs_end_to_end_against_a_compiled_grammar() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let (dir, path) = write_source()?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    // -- Exec
    let args = serde_json::json!({"path": path, "language": "rust", "name": "Status"});
    let all = AstRefsTool::run(
        &args,
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("refs must succeed: {e:?}"))?;
    let all_face = <AstRefsTool as GrammarTool>::model_face(&args, all.as_content());
    let capped_args = serde_json::json!({
        "path": path,
        "language": "rust",
        "name": "Status",
        "max_matches": 1
    });
    let capped = AstRefsTool::run(
        &capped_args,
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .map_err(|e| format!("refs must succeed: {e:?}"))?;
    let capped_face = <AstRefsTool as GrammarTool>::model_face(&capped_args, capped.as_content());
    let all = tool_json(all)?;
    let capped = tool_json(capped)?;

    // -- Check
    let matches = all["matches"].as_array().ok_or("matches array")?;
    assert_eq!(matches.len(), 3, "three `Status` occurrences");
    assert_eq!(all["total_matches"], 3);
    assert_eq!(all["truncated"], false);
    assert!(
        matches
            .iter()
            .all(|m| m["captures"]["name"]["text"] == "Status"),
        "every capture must carry the searched name"
    );
    assert_eq!(
        all_face,
        "  name: Status @ 1:8-1:14\n  name: Status @ 3:20-3:26\n  name: Status @ 8:13-8:19\n3 matches",
        "the refs face lists each occurrence, then the count"
    );
    assert!(
        !all_face.lines().any(|line| line.starts_with("match")),
        "the refs face must carry no pattern head: {all_face}"
    );
    let capped_matches = capped["matches"].as_array().ok_or("matches array")?;
    assert_eq!(capped_matches.len(), 1, "max_matches must cap the matches");
    assert_eq!(capped["total_matches"], 3);
    assert_eq!(capped["truncated"], true);
    assert_eq!(
        capped_face, "  name: Status @ 1:8-1:14\n3 matches, truncated",
        "a truncated refs face marks the count line"
    );
    Ok(())
}
