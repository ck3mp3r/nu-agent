//! The six `ast` mode faces over real grammar answers.

use super::*;

/// Every mode's real answer builds its own face: the shape the canned face
/// tests construct is the shape the handler produces, and the face is never the
/// JSON envelope the default face would serialize.
#[tokio::test]
#[serial_test::serial]
async fn ast_mode_faces_hold_over_real_answers() -> Result<()> {
    // -- Setup & Fixtures
    let Some(_env) = GrammarEnv::install("rust")? else {
        return Ok(());
    };
    let (dir, path) = write_fixture("mod outer {\n    fn inner() {}\n}\n\nfn top() {}\n", "rs")?;
    let path = path.to_str().ok_or("path must be UTF-8")?;
    let stores = GrammarStores::default();

    let cases: Vec<(serde_json::Value, &str)> = vec![
        (
            serde_json::json!({
                "mode": "query",
                "path": path,
                "language": "rust",
                "query": "(function_item name: (identifier) @fn-name)"
            }),
            "  fn-name: inner @ 2:8-2:13",
        ),
        (
            serde_json::json!({
                "mode": "refs",
                "path": path,
                "language": "rust",
                "name": "inner"
            }),
            "  name: inner @ 2:8-2:13",
        ),
        (
            serde_json::json!({
                "mode": "nodes",
                "path": path,
                "language": "rust",
                "node_type": "function_item",
                "include_text": true
            }),
            "  @ 2:5-2:18 fn inner() {}",
        ),
        (
            serde_json::json!({"mode": "tree", "path": path, "language": "rust"}),
            "(source_file",
        ),
        (
            serde_json::json!({"mode": "outline", "path": path, "language": "rust"}),
            "\n    function_item inner @ 2:5",
        ),
        (
            serde_json::json!({"mode": "definitions", "path": path, "language": "rust"}),
            "\n  function_item inner @ 2:5",
        ),
        (
            serde_json::json!({
                "mode": "definitions",
                "path": path,
                "language": "rust",
                "max_matches": 1
            }),
            "3 definitions, truncated",
        ),
    ];

    // -- Exec & Check
    for (args, marker) in cases {
        let mode = args["mode"].as_str().ok_or("a case must name its mode")?;
        let output = AstTool::run(
            &args,
            dir.path(),
            &CancelProbe::new(&CancelTx::new("test", 8)),
            &stores,
        )
        .map_err(|e| format!("mode '{mode}' must succeed: {e:?}"))?;
        let content = output.as_content();
        let face = <AstTool as GrammarTool>::model_face(&args, content);
        assert_ne!(
            face,
            crate::tools::limits::blocks_face(content).unwrap_or_default(),
            "case '{mode}': the face must be the mode's own, not the JSON envelope"
        );
        assert!(
            face.contains(marker),
            "case '{mode}': the face must carry '{marker}', got '{face}'"
        );
    }
    Ok(())
}
