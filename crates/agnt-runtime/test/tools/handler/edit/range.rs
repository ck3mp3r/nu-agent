use super::*;

// ═══════════════════════════════════════════════════════════════════════════════
// Tests: edit line range
// ═══════════════════════════════════════════════════════════════════════════════

/// The window a read returns and the range an edit names must be the same lines:
/// the read's `version` is the guard, and the answer states both line counts.
#[tokio::test]
async fn edit_range_replaces_the_window_the_read_returned() -> Result<()> {
    // -- Setup & Fixtures
    struct Case {
        name: &'static str,
        seed: &'static str,
        range: (usize, usize),
        replacement: &'static str,
        expected_content: &'static str,
        expected_previous_lines: usize,
        expected_new_lines: usize,
    }

    let cases = vec![
        Case {
            name: "replaces the window read returned",
            seed: "one\ntwo\nthree\nfour\n",
            range: (2, 3),
            replacement: "TWO\nTHREE\n",
            expected_content: "one\nTWO\nTHREE\nfour\n",
            expected_previous_lines: 4,
            expected_new_lines: 4,
        },
        Case {
            name: "an empty replacement deletes the window",
            seed: "one\ntwo\nthree\nfour\n",
            range: (2, 3),
            replacement: "",
            expected_content: "one\nfour\n",
            expected_previous_lines: 4,
            expected_new_lines: 2,
        },
        Case {
            name: "a replacement may add lines",
            seed: "one\ntwo\nthree\nfour\n",
            range: (4, 4),
            replacement: "a\nb\nc\n",
            expected_content: "one\ntwo\nthree\na\nb\nc\n",
            expected_previous_lines: 4,
            expected_new_lines: 6,
        },
    ];

    // -- Exec & Check
    for case in cases {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("target.txt");
        std::fs::write(&path, case.seed)?;
        let path_str = path.to_str().ok_or("temp path must be UTF-8")?.to_string();

        let read = crate::tools::handler::read::ReadTool::execute(
            &serde_json::json!({
                "path": &path_str,
                "offset": case.range.0,
                "limit": case.range.1 - case.range.0 + 1
            }),
            dir.path(),
            &CancelTx::new("test", 8),
        )
        .await
        .map_err(|e| format!("case '{}': read failed: {e:?}", case.name))?;
        let read = read
            .as_json()
            .ok_or("read must answer with one JSON block")?;
        let version = read["version"]
            .as_str()
            .ok_or("read must carry a version")?
            .to_string();

        let response = EditTool::execute(
            &serde_json::json!({
                "path": &path_str,
                "expected_version": version,
                "operation": {
                    "type": "range",
                    "range": format!("{}-{}", case.range.0, case.range.1),
                    "replacement": case.replacement
                }
            }),
            dir.path(),
            &CancelTx::new("test", 8),
        )
        .await
        .map_err(|e| format!("case '{}': {e:?}", case.name))?;
        let response = response
            .as_json()
            .ok_or("edit must answer with one JSON block")?;

        assert_eq!(response["applied"], true, "case '{}': applied", case.name);
        assert_eq!(response["wrote"], true, "case '{}': wrote", case.name);
        assert_eq!(
            response["stats"]["previous_lines"], case.expected_previous_lines,
            "case '{}': previous lines",
            case.name
        );
        assert_eq!(
            response["stats"]["new_lines"], case.expected_new_lines,
            "case '{}': new lines",
            case.name
        );
        assert_eq!(
            std::fs::read_to_string(&path)?,
            case.expected_content,
            "case '{}': file content",
            case.name
        );
    }
    Ok(())
}

/// A window-hash mismatch fails the call, and the message carries the current
/// lines with their numbers, so the model reconciles without reading again.
#[tokio::test]
async fn edit_range_mismatch_carries_the_current_numbered_lines() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("target.txt");
    let seed = "one\ntwo\nthree\nfour\n";
    std::fs::write(&path, seed)?;
    let args = serde_json::json!({
        "path": path.to_str().ok_or("temp path must be UTF-8")?,
        "expected_version": crate::tools::fs::core::version_token("a stale window\n"),
        "operation": {
            "type": "range",
            "range": "2-3",
            "replacement": "x\n"
        }
    });

    // -- Exec
    let error = EditTool::execute(&args, dir.path(), &CancelTx::new("test", 8))
        .await
        .err()
        .ok_or("a stale window token must fail the tool call")?;

    // -- Check
    assert_eq!(
        error.kind,
        crate::tools::handler::ToolErrorKind::InvalidArgs,
        "a stale window token is an argument error"
    );
    assert!(
        error.message.contains("2: two\n3: three\n"),
        "the message must carry the current numbered lines, got: {}",
        error.message
    );
    assert!(
        error.details.is_none(),
        "the record must carry no payload, got: {:?}",
        error.details
    );
    assert_eq!(
        std::fs::read_to_string(&path)?,
        seed,
        "a refused range edit must leave the file untouched"
    );
    Ok(())
}

/// A range that cannot name lines of the file fails the call, and the message
/// states the shape and how many lines the file has.
#[tokio::test]
async fn edit_range_argument_errors_fail_the_tool_call() -> Result<()> {
    // -- Setup & Fixtures
    struct Case {
        name: &'static str,
        operation: serde_json::Value,
        with_version: bool,
        expected_message: &'static str,
    }

    let cases = vec![
        Case {
            name: "end past the file's lines",
            operation: serde_json::json!({
                "type": "range", "range": "3-9", "replacement": "x\n"
            }),
            with_version: true,
            expected_message: "the file has 4 lines",
        },
        Case {
            name: "start after end",
            operation: serde_json::json!({
                "type": "range", "range": "4-3", "replacement": "x\n"
            }),
            with_version: true,
            expected_message: "the file has 4 lines",
        },
        Case {
            name: "a range that is not numeric",
            operation: serde_json::json!({
                "type": "range", "range": "two-four", "replacement": "x\n"
            }),
            with_version: true,
            expected_message: "the file has 4 lines",
        },
        Case {
            name: "a missing range",
            operation: serde_json::json!({"type": "range", "replacement": "x\n"}),
            with_version: true,
            expected_message: "missing field `operation.range`",
        },
        Case {
            name: "a missing expected version",
            operation: serde_json::json!({
                "type": "range", "range": "1-1", "replacement": "x\n"
            }),
            with_version: false,
            expected_message: "missing expected_version for mutating operation",
        },
    ];

    // -- Exec & Check
    for case in cases {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("target.txt");
        let seed = "one\ntwo\nthree\nfour\n";
        std::fs::write(&path, seed)?;
        let mut args = serde_json::json!({
            "path": path.to_str().ok_or("temp path must be UTF-8")?,
            "operation": case.operation,
        });
        if case.with_version {
            args["expected_version"] =
                serde_json::json!(crate::tools::fs::core::version_token("two\n"));
        }

        let error = EditTool::execute(&args, dir.path(), &CancelTx::new("test", 8))
            .await
            .err()
            .ok_or_else(|| format!("case '{}': the call must fail", case.name))?;

        assert_eq!(
            error.kind,
            crate::tools::handler::ToolErrorKind::InvalidArgs,
            "case '{}': kind",
            case.name
        );
        assert!(
            error.message.contains(case.expected_message),
            "case '{}': message must contain {:?}, got: {}",
            case.name,
            case.expected_message,
            error.message
        );
        assert_eq!(
            std::fs::read_to_string(&path)?,
            seed,
            "case '{}': a rejected range edit must leave the file untouched",
            case.name
        );
    }
    Ok(())
}

/// The permission gate's preview draws the proposed diff for a range edit and
/// writes nothing.
#[test]
fn edit_range_preview_shows_the_diff_without_writing() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("target.txt");
    let seed = "one\ntwo\nthree\n";
    std::fs::write(&path, seed)?;
    let args = serde_json::json!({
        "path": path.to_str().ok_or("temp path must be UTF-8")?,
        "expected_version": crate::tools::fs::core::version_token("two\n"),
        "operation": {
            "type": "range",
            "range": "2-2",
            "replacement": "TWO\n"
        }
    });

    // -- Exec
    let diff = EditTool::preview(&args, dir.path())
        .ok_or("preview must produce the proposed diff for a valid range plan")?;

    // -- Check
    assert!(
        diff.contains("-two") && diff.contains("+TWO"),
        "the diff must carry the replaced line, got: {diff:?}"
    );
    assert_eq!(
        std::fs::read_to_string(&path)?,
        seed,
        "a preview must not write"
    );
    Ok(())
}
