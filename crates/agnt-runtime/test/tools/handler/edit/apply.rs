use super::*;
use agnt_kernel::bus::CancelEvent;

#[test]
fn edit_apply_and_preview_table() -> Result<()> {
    // -- Setup & Fixtures
    struct Case {
        name: &'static str,
        seed: Option<&'static str>,
        mode: Option<&'static str>,
        operation: serde_json::Value,
        expected_applied: bool,
        expected_wrote: bool,
        expected_would_change: Option<bool>,
        expected_diff_contains: Option<&'static str>,
        expected_content: &'static str,
    }

    let cases = vec![
        Case {
            name: "apply search_replace modifies the file",
            seed: Some("hello world\n"),
            mode: None,
            operation: serde_json::json!({
                "type": "search_replace",
                "search": "world",
                "replacement": "there"
            }),
            expected_applied: true,
            expected_wrote: true,
            expected_would_change: Some(true),
            expected_diff_contains: None,
            expected_content: "hello there\n",
        },
        Case {
            name: "preview returns a diff without writing",
            seed: Some("hello world\n"),
            mode: Some("preview"),
            operation: serde_json::json!({
                "type": "search_replace",
                "search": "world",
                "replacement": "there"
            }),
            expected_applied: false,
            expected_wrote: false,
            expected_would_change: Some(true),
            expected_diff_contains: Some("world"),
            expected_content: "hello world\n",
        },
        Case {
            name: "create writes a new file",
            seed: None,
            mode: None,
            operation: serde_json::json!({"type": "create", "content": "new content\n"}),
            expected_applied: true,
            expected_wrote: true,
            expected_would_change: None,
            expected_diff_contains: None,
            expected_content: "new content\n",
        },
    ];

    // -- Exec & Check
    for case in cases {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("test.txt");
        if let Some(seed) = case.seed {
            std::fs::write(&path, seed)?;
        }
        let mut args = serde_json::json!({
            "path": path.to_str().ok_or("temp path must be UTF-8")?,
            "operation": case.operation,
        });
        if let Some(mode) = case.mode {
            args["mode"] = serde_json::json!(mode);
        }

        let result = EditTool::run(&args, dir.path(), &probe()).map_err(|e| format!("{e:?}"))?;
        let result = result
            .as_json()
            .ok_or("edit must answer with one JSON block")?;

        assert_eq!(
            result["applied"], case.expected_applied,
            "case '{}': applied",
            case.name
        );
        assert_eq!(
            result["wrote"], case.expected_wrote,
            "case '{}': wrote",
            case.name
        );
        if let Some(would_change) = case.expected_would_change {
            assert_eq!(
                result["would_change"], would_change,
                "case '{}': would_change",
                case.name
            );
        }
        if let Some(fragment) = case.expected_diff_contains {
            let diff = result["diff"].as_str().ok_or("diff must be a string")?;
            assert!(
                diff.contains(fragment),
                "case '{}': diff must contain {fragment}, got {diff}",
                case.name
            );
        }
        assert_eq!(
            std::fs::read_to_string(&path)?,
            case.expected_content,
            "case '{}': file content",
            case.name
        );
    }
    Ok(())
}

#[test]
fn edit_create_preview_conflict_carries_no_diagnostic() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("target.txt");
    std::fs::write(&path, "already here\n")?;
    let args = serde_json::json!({
        "path": path.to_str().ok_or("temp path must be UTF-8")?,
        "mode": "preview",
        "operation": {"type": "create", "content": "new content\n"}
    });

    // -- Exec
    let result = EditTool::run(&args, dir.path(), &probe()).map_err(|e| format!("{e:?}"))?;
    let result = result
        .as_json()
        .ok_or("edit must answer with one JSON block")?;

    // -- Check
    assert_eq!(
        result["conflict"], true,
        "the plan reports that the target exists"
    );
    assert_eq!(result["applied"], false, "a preview applies nothing");
    assert_eq!(
        result["would_change"], false,
        "the plan cannot change the file"
    );
    assert!(
        result["diagnostics"]
            .as_array()
            .is_some_and(|entries| entries.is_empty()),
        "the envelope carries no diagnostic, got: {:?}",
        result["diagnostics"]
    );
    assert_eq!(std::fs::read_to_string(&path)?, "already here\n");
    Ok(())
}

#[test]
fn edit_error_table() -> Result<()> {
    // -- Setup & Fixtures
    enum VersionSpec {
        Literal(&'static str),
        Omitted,
    }

    struct Case {
        name: &'static str,
        seed: &'static str,
        version: VersionSpec,
        operation: serde_json::Value,
        expected_message: &'static str,
    }

    let cases = vec![
        Case {
            name: "a version on a search_replace is rejected",
            seed: "hello world\n",
            version: VersionSpec::Literal("wrong-version"),
            operation: serde_json::json!({
                "type": "search_replace",
                "search": "world",
                "replacement": "there"
            }),
            expected_message: "expected_version applies only to operation.type = 'range'",
        },
        Case {
            name: "noop when the replacement equals the search",
            seed: "hello world\n",
            version: VersionSpec::Omitted,
            operation: serde_json::json!({
                "type": "search_replace",
                "search": "world",
                "replacement": "world"
            }),
            expected_message: "the replacement is already present at line 1 — the edit is already applied",
        },
        Case {
            name: "search not found names the closest lines",
            seed: "hello world\n",
            version: VersionSpec::Omitted,
            operation: serde_json::json!({
                "type": "search_replace",
                "search": "absent-token",
                "replacement": "there"
            }),
            expected_message: "search string not found; closest lines: 1: hello world",
        },
        Case {
            name: "create on an existing file conflicts",
            seed: "already here\n",
            version: VersionSpec::Omitted,
            operation: serde_json::json!({"type": "create", "content": "new content\n"}),
            expected_message: "already exists",
        },
    ];

    // -- Exec & Check
    for case in cases {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("test.txt");
        std::fs::write(&path, case.seed)?;
        let mut args = serde_json::json!({
            "path": path.to_str().ok_or("temp path must be UTF-8")?,
            "operation": case.operation,
        });
        match case.version {
            VersionSpec::Literal(version) => {
                args["expected_version"] = serde_json::json!(version);
            }
            VersionSpec::Omitted => {}
        }

        let error = EditTool::run(&args, dir.path(), &probe())
            .err()
            .ok_or("this edit must fail the tool call")?;

        assert!(
            error.message.contains(case.expected_message),
            "case '{}': message must contain '{}', got: {}",
            case.name,
            case.expected_message,
            error.message
        );
        let details = error.details.as_ref();
        assert!(
            details.is_none(),
            "case '{}': the record must carry no payload, got: {details:?}",
            case.name
        );
        assert_eq!(
            std::fs::read_to_string(&path)?,
            case.seed,
            "case '{}': file must be untouched",
            case.name
        );
    }
    Ok(())
}

#[test]
fn edit_missing_file_returns_error() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("nonexistent.txt");
    let args = serde_json::json!({
        "path": path.to_str().ok_or("temp path must be UTF-8")?,
        "operation": {
            "type": "search_replace",
            "search": "foo",
            "replacement": "bar"
        }
    });

    // -- Exec
    let error = EditTool::run(&args, dir.path(), &probe())
        .err()
        .ok_or("a missing file must fail the tool call")?;

    // -- Check
    assert!(
        error.message.contains("No such file or directory") || error.message.contains("not found"),
        "the message must name the missing file, got: {}",
        error.message
    );
    assert!(
        error.details.is_none(),
        "the record must carry no payload, got: {:?}",
        error.details
    );
    assert!(!path.exists(), "a rejected edit must not create the file");
    Ok(())
}

#[test]
fn edit_json_shape_preserved() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("test.txt");
    std::fs::write(&path, "hello world\n")?;
    let args = serde_json::json!({
        "path": path.to_str().ok_or("temp path must be UTF-8")?,
        "operation": {
            "type": "search_replace",
            "search": "world",
            "replacement": "there"
        }
    });
    let result = EditTool::run(&args, dir.path(), &probe()).map_err(|e| format!("{e:?}"))?;
    let result = result
        .as_json()
        .ok_or("edit must answer with one JSON block")?;
    for field in [
        "path",
        "mode",
        "applied",
        "would_change",
        "diff",
        "stats",
        "diagnostics",
        "changed",
        "wrote",
        "noop",
        "conflict",
    ] {
        assert!(result.get(field).is_some(), "missing field: {field}");
    }
    Ok(())
}

/// A cancel that lands after the probe subscribed and before the apply call
/// stops the write: the answer is the not-run kind and the file keeps its
/// content.
#[tokio::test]
async fn edit_apply_stops_on_a_cancel_before_the_write() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("test.txt");
    std::fs::write(&path, "hello world\n")?;
    let bus = crate::bus::Bus::default();
    let stop = CancelProbe::new(bus.cancel());
    bus.cancel()
        .send(CancelEvent::Requested)
        .await
        .map_err(|error| format!("the cancel must reach the probe: {error}"))?;
    let args = serde_json::json!({
        "path": path.to_str().ok_or("temp path must be UTF-8")?,
        "operation": {
            "type": "search_replace",
            "search": "world",
            "replacement": "there"
        }
    });

    // -- Exec
    let error = EditTool::run(&args, dir.path(), &stop)
        .err()
        .ok_or("a stopped edit must answer an error")?;

    // -- Check
    assert_eq!(
        error.kind,
        crate::tools::handler::ToolErrorKind::Cancelled,
        "kind: {error:?}"
    );
    assert!(
        error.message.contains("edit cancelled by user"),
        "message must carry the cancel, got: {}",
        error.message
    );
    assert_eq!(
        std::fs::read_to_string(&path)?,
        "hello world\n",
        "a cancelled edit must not write"
    );
    Ok(())
}
