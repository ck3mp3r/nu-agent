//! The read → range edit → search_replace loop the pair exists for, end to end.

use super::*;
use crate::tools::handler::read::ReadTool;

/// The whole designed loop, with one read: the read hands the window's token and
/// numbers its lines, the range edit spends that token on exactly those lines, and
/// the follow-up search_replace is answered "already applied" — so the model never
/// reads the file again to find out where it stands.
#[tokio::test]
async fn edit_chain_read_range_then_search_replace_needs_no_re_read() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let name = "service.py";
    let path = dir.path().join(name);
    std::fs::write(
        &path,
        "def start():\n    return 1\n\ndef stop():\n    return 0\n",
    )?;

    // -- Exec: 1. read the window this loop edits
    let read = crate::tools::handler::read::ReadTool::execute(
        &serde_json::json!({ "path": name, "offset": 1, "limit": 2 }),
        dir.path(),
        &CancelTx::new("test", 8),
    )
    .await
    .map_err(|e| format!("read: {e:?}"))?;
    let read = read
        .as_json()
        .ok_or("read must answer with one JSON block")?;

    // -- Check: the face numbers the lines and names the window's token
    assert_eq!(
        ReadTool::model_face(&[ToolResultContent::json(read.clone())]),
        format!(
            "service.py: lines 1..2 of 5 (version {})\n\n1: def start():\n2:     return 1\n",
            read["version"]
                .as_str()
                .ok_or("read must carry a version")?
        ),
        "the read face must carry the window's token and numbered lines"
    );
    let version = read["version"]
        .as_str()
        .ok_or("read must carry a version")?
        .to_string();

    // -- Exec: 2. replace exactly that window
    let range = EditTool::execute(
        &serde_json::json!({
            "path": name,
            "expected_version": version,
            "operation": {
                "type": "range",
                "range": "1-2",
                "replacement": "def start():\n    return 2\n"
            }
        }),
        dir.path(),
        &CancelTx::new("test", 8),
    )
    .await
    .map_err(|e| format!("range edit: {e:?}"))?;
    let range = range
        .as_json()
        .ok_or("edit must answer with one JSON block")?;

    // -- Check: the diff is the face, and the answer carries the new window's token
    let diff = range["diff"].as_str().ok_or("diff must be a string")?;
    assert!(
        diff.contains("-    return 1") && diff.contains("+    return 2"),
        "the range edit's diff must carry the replaced line, got: {diff:?}"
    );
    assert_eq!(
        range["new_version"],
        crate::tools::fs::core::version_token("def start():\n    return 2\n"),
        "the answer must carry the new window's token"
    );

    // -- Exec: 3. repeat the same change as a search_replace, with no version
    let error = EditTool::execute(
        &serde_json::json!({
            "path": name,
            "operation": {
                "type": "search_replace",
                "search": "return 1",
                "replacement": "return 2"
            }
        }),
        dir.path(),
        &CancelTx::new("test", 8),
    )
    .await
    .err()
    .ok_or("a search whose replacement already landed must fail the tool call")?;

    // -- Check: the miss says where the change landed, and the file is the loop's result
    assert_eq!(
        error.message,
        "edit no change: the replacement is already present at line 2 — the edit is already applied",
        "the miss must say the change already landed, without a re-read"
    );
    assert_eq!(
        std::fs::read_to_string(&path)?,
        "def start():\n    return 2\n\ndef stop():\n    return 0\n",
        "the loop's result must stand"
    );
    Ok(())
}
