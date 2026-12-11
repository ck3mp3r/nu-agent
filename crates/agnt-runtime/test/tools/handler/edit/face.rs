use super::*;

use crate::tools::handler::IntoExecutionError;

// ---------------------------------------------------------------------------
// The edit face: the diff text alone
// ---------------------------------------------------------------------------

/// WHEN `edit` answers `Ok`, THEN its face is the `diff` text alone: the answer
/// carries no second content face.
#[test]
fn edit_model_face_is_the_diff_alone() -> Result<()> {
    // -- Setup & Fixtures
    let diff = "--- a/sample.txt\n+++ b/sample.txt\n@@ -1 +1 @@\n-old\n+new\n";
    let cases = [("a written diff", diff), ("an empty diff", "")];

    // -- Exec & Check
    for (name, diff) in cases {
        let blocks = vec![edit_payload(diff)];
        let face = EditTool::model_face(&blocks);
        assert_eq!(face, diff, "case '{name}': the face is the diff alone");
    }
    Ok(())
}

/// A shape the handler never produces falls back to the block face: the check
/// is a parse of the whole payload, never a string search.
#[test]
fn edit_model_face_falls_back_for_a_foreign_shape() -> Result<()> {
    // -- Setup & Fixtures
    let cases: Vec<(&str, Vec<ToolResultContent>)> = vec![
        ("plain text", vec![ToolResultContent::text("+new")]),
        (
            "a missing diff",
            vec![ToolResultContent::json(
                serde_json::json!({"path": "a.txt"}),
            )],
        ),
        (
            "a diff that is not a string",
            vec![ToolResultContent::json(
                serde_json::json!({"path": "a.txt", "diff": 42}),
            )],
        ),
        (
            "more than one block",
            vec![edit_payload("+new"), ToolResultContent::text("trailing")],
        ),
    ];

    // -- Exec & Check
    for (name, blocks) in cases {
        let face = EditTool::model_face(&blocks);
        assert_eq!(
            face,
            crate::tools::limits::blocks_face(&blocks).unwrap_or_default(),
            "case '{name}': an unknown shape must fall back to the block face"
        );
    }
    Ok(())
}

/// WHEN any edit failure record routes through `IntoExecutionError`, THEN the
/// model output is the record's own sentence as plain text: no JSON envelope
/// around it, and nothing else in the face.
#[tokio::test]
async fn edit_failures_give_the_model_the_plain_sentence() -> Result<()> {
    // -- Setup & Fixtures: a miss, a version on a search_replace, a create
    // conflict, and an io failure — the four shapes the failure paths produce.
    enum Fixture {
        Miss,
        VersionOnSearchReplace,
        CreateConflict,
        MissingFile,
    }

    let cases = [
        ("a miss", Fixture::Miss, "search string not found"),
        (
            "a version on a search_replace",
            Fixture::VersionOnSearchReplace,
            "expected_version applies only",
        ),
        (
            "a create conflict",
            Fixture::CreateConflict,
            "already exists",
        ),
        ("an io failure", Fixture::MissingFile, "No such file"),
    ];

    // -- Exec & Check
    for (name, fixture, expected_prefix) in cases {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("target.txt");
        let args = match fixture {
            Fixture::Miss => {
                let seed = "hello world\n";
                std::fs::write(&path, seed)?;
                serde_json::json!({
                    "path": path.to_str().ok_or("temp path must be UTF-8")?,
                    "operation": {
                        "type": "search_replace",
                        "search": "absent-token",
                        "replacement": "there"
                    }
                })
            }
            Fixture::VersionOnSearchReplace => {
                std::fs::write(&path, "hello world\n")?;
                serde_json::json!({
                    "path": path.to_str().ok_or("temp path must be UTF-8")?,
                    "expected_version": "wrong-version",
                    "operation": {
                        "type": "search_replace",
                        "search": "world",
                        "replacement": "there"
                    }
                })
            }
            Fixture::CreateConflict => {
                std::fs::write(&path, "already here\n")?;
                serde_json::json!({
                    "path": path.to_str().ok_or("temp path must be UTF-8")?,
                    "operation": {"type": "create", "content": "new content\n"}
                })
            }
            Fixture::MissingFile => serde_json::json!({
                "path": path.to_str().ok_or("temp path must be UTF-8")?,
                "operation": {
                    "type": "search_replace",
                    "search": "world",
                    "replacement": "there"
                }
            }),
        };

        let record = EditTool::execute(&args, dir.path(), &CancelTx::new("test", 8))
            .await
            .err()
            .ok_or("this edit must fail the tool call")?;
        let message = record.message.clone();
        assert!(
            message.contains(expected_prefix),
            "case '{name}': the message names the reason, got: {message}"
        );
        assert!(
            record.details.is_none(),
            "case '{name}': the record carries no payload, got: {:?}",
            record.details
        );

        let mapped = record.into_execution_error(4096)?;
        let face = mapped.model_feedback().unwrap_or_default();
        assert_eq!(
            mapped.model_feedback(),
            Some(message.as_str()),
            "case '{name}': the model reads the sentence alone"
        );
        assert!(
            !face.contains('{'),
            "case '{name}': the face carries no JSON envelope, got: {face:?}"
        );
    }
    Ok(())
}

// region:    --- Test Support

/// One structured edit result, shaped exactly as the handler answers: the whole
/// contract response the settle site used to store.
fn edit_payload(diff: &str) -> ToolResultContent {
    ToolResultContent::json(serde_json::json!({
        "path": "sample.txt",
        "mode": "apply",
        "proposal_id": serde_json::Value::Null,
        "applied": true,
        "would_change": true,
        "diff": diff,
        "stats": {
            "replacements": 1,
            "previous_bytes": 10,
            "new_bytes": 10,
            "previous_lines": 2,
            "new_lines": 2,
            "files_changed": 1,
            "insertions": 1,
            "deletions": 1,
            "diff_truncated": false,
            "omitted_files": 0,
            "omitted_hunks": 0
        },
        "diagnostics": [],
        "changed": true,
        "replacements": 1,
        "wrote": true,
        "noop": false,
        "conflict": false,
        "expected_version": serde_json::Value::Null,
        "previous_version": "v0",
        "new_version": "v1"
    }))
}

// endregion: --- Test Support
