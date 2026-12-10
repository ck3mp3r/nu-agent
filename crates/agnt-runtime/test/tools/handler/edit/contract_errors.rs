//! Edit-tool argument-contract tests.
//!
//! The edit tool answers a malformed request with a plain-text failure: the
//! record states the reason and carries no structured payload, so the model
//! reads a sentence it can act on rather than a JSON envelope. These tests pin
//! the message for each rejected argument shape.

use super::*;

// region:    --- Test Support

/// Run the edit tool against a seeded file and return the failure record it
/// answers. A rejected request fails the tool call.
async fn execute_failure(
    dir: &std::path::Path,
    args: serde_json::Value,
) -> Result<crate::tools::handler::ErrorRecord> {
    EditTool::execute(&args, dir, &CancelTx::new("test", 8))
        .await
        .err()
        .ok_or_else(|| "a rejected request must fail the tool call".into())
}

/// Run the edit tool against a seeded file and return its success payload.
async fn execute(dir: &std::path::Path, args: serde_json::Value) -> Result<serde_json::Value> {
    let output = EditTool::execute(&args, dir, &CancelTx::new("test", 8))
        .await
        .map_err(|e| format!("the edit tool must answer with a result: {e:?}"))?;
    output
        .as_json()
        .cloned()
        .ok_or_else(|| "the edit tool must answer with one JSON block".into())
}

// endregion: --- Test Support

#[tokio::test]
async fn edit_invalid_mode_fails_the_tool_call() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("target.txt");
    std::fs::write(&path, "hello\n")?;
    let args = serde_json::json!({
        "path": path.to_str().ok_or("temp path must be UTF-8")?,
        "mode": "sideways",
        "operation": {"type": "search_replace", "search": "hello", "replacement": "bye"}
    });

    // -- Exec
    let error = execute_failure(dir.path(), args).await?;

    // -- Check
    assert_eq!(
        error.kind,
        crate::tools::handler::ToolErrorKind::InvalidArgs,
        "an invalid mode is an argument error"
    );
    assert!(
        error.message.contains("Invalid edit.mode 'sideways'"),
        "got: {}",
        error.message
    );
    assert!(
        error.details.is_none(),
        "the record must carry no payload, got: {:?}",
        error.details
    );
    assert_eq!(
        std::fs::read_to_string(&path)?,
        "hello\n",
        "a rejected request must leave the file untouched"
    );
    Ok(())
}

#[tokio::test]
async fn edit_invalid_operation_type_fails_the_tool_call() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("target.txt");
    std::fs::write(&path, "hello\n")?;
    let args = serde_json::json!({
        "path": path.to_str().ok_or("temp path must be UTF-8")?,
        "operation": {"type": "rename"}
    });

    // -- Exec
    let error = execute_failure(dir.path(), args).await?;

    // -- Check
    assert_eq!(
        error.kind,
        crate::tools::handler::ToolErrorKind::InvalidArgs
    );
    assert!(
        error
            .message
            .contains("Invalid edit.operation.type 'rename'"),
        "got: {}",
        error.message
    );
    assert!(
        error.details.is_none(),
        "the record must carry no payload, got: {:?}",
        error.details
    );
    Ok(())
}

#[tokio::test]
async fn edit_missing_operation_fields_fail_the_tool_call() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("target.txt");
    std::fs::write(&path, "hello\n")?;
    let path_str = path.to_str().ok_or("temp path must be UTF-8")?.to_string();
    let cases: Vec<(&str, serde_json::Value, &str)> = vec![
        (
            "create without content",
            serde_json::json!({"type": "create"}),
            "missing field `operation.content`",
        ),
        (
            "search_replace without search",
            serde_json::json!({"type": "search_replace", "replacement": "bye"}),
            "missing field `operation.search`",
        ),
        (
            "search_replace without replacement",
            serde_json::json!({"type": "search_replace", "search": "hello"}),
            "missing field `operation.replacement`",
        ),
    ];

    // -- Exec & Check
    for (name, operation, expected) in cases {
        let args = serde_json::json!({"path": path_str, "operation": operation});
        let error = execute_failure(dir.path(), args).await?;
        assert_eq!(
            error.kind,
            crate::tools::handler::ToolErrorKind::InvalidArgs,
            "case '{name}': kind"
        );
        assert!(
            error.message.contains(expected),
            "case '{name}': message must contain {expected:?}, got: {}",
            error.message
        );
        assert!(
            error.details.is_none(),
            "case '{name}': the record must carry no payload, got: {:?}",
            error.details
        );
    }
    assert_eq!(
        std::fs::read_to_string(&path)?,
        "hello\n",
        "rejected requests must leave the file untouched"
    );
    Ok(())
}

#[tokio::test]
async fn edit_invalid_match_mode_and_occurrence_fail_the_tool_call() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("target.txt");
    std::fs::write(&path, "hello\n")?;
    let path_str = path.to_str().ok_or("temp path must be UTF-8")?.to_string();
    let cases: Vec<(&str, serde_json::Value, &str)> = vec![
        (
            "invalid match_mode",
            serde_json::json!({
                "type": "search_replace",
                "search": "hello",
                "replacement": "bye",
                "match_mode": "fuzzy"
            }),
            "Invalid edit.match_mode 'fuzzy'",
        ),
        (
            "invalid occurrence",
            serde_json::json!({
                "type": "search_replace",
                "search": "hello",
                "replacement": "bye",
                "occurrence": "second"
            }),
            "Invalid edit.occurrence 'second'",
        ),
    ];

    // -- Exec & Check
    for (name, operation, expected) in cases {
        let args = serde_json::json!({"path": path_str, "operation": operation});
        let error = execute_failure(dir.path(), args).await?;
        assert_eq!(
            error.kind,
            crate::tools::handler::ToolErrorKind::InvalidArgs,
            "case '{name}': kind"
        );
        assert!(
            error.message.contains(expected),
            "case '{name}': message must contain {expected:?}, got: {}",
            error.message
        );
        assert!(
            error.details.is_none(),
            "case '{name}': the record must carry no payload, got: {:?}",
            error.details
        );
    }
    Ok(())
}

#[tokio::test]
async fn edit_missing_required_arguments_fail_the_tool_call() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let cases: Vec<(&str, serde_json::Value)> = vec![
        (
            "missing path",
            serde_json::json!({"operation": {"type": "create", "content": "x"}}),
        ),
        (
            "missing operation",
            serde_json::json!({"path": "target.txt"}),
        ),
    ];

    // -- Exec & Check
    for (name, args) in cases {
        let error = execute_failure(dir.path(), args).await?;
        assert_eq!(
            error.kind,
            crate::tools::handler::ToolErrorKind::InvalidArgs,
            "case '{name}': kind"
        );
        assert!(
            error.message.contains("Invalid edit arguments"),
            "case '{name}': message, got: {}",
            error.message
        );
        assert!(
            error.details.is_none(),
            "case '{name}': the record must carry no payload, got: {:?}",
            error.details
        );
    }
    Ok(())
}

#[tokio::test]
async fn edit_create_with_missing_parent_directory_fails_the_tool_call() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("missing-dir").join("target.txt");
    let args = serde_json::json!({
        "path": path.to_str().ok_or("temp path must be UTF-8")?,
        "operation": {"type": "create", "content": "new content\n"}
    });

    // -- Exec
    let error = execute_failure(dir.path(), args).await?;

    // -- Check
    assert_eq!(error.kind, crate::tools::handler::ToolErrorKind::Other);
    assert!(
        error.message.contains("Parent directory does not exist"),
        "got: {}",
        error.message
    );
    assert!(
        error.details.is_none(),
        "the record must carry no payload, got: {:?}",
        error.details
    );
    assert!(!path.exists(), "a rejected create must not write the file");
    Ok(())
}

#[tokio::test]
async fn edit_regex_all_occurrences_replaces_every_match() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("target.txt");
    let seed = "item-1\nitem-2\nitem-3\n";
    std::fs::write(&path, seed)?;
    let args = serde_json::json!({
        "path": path.to_str().ok_or("temp path must be UTF-8")?,
        "expected_version": crate::tools::fs::core::version_token(seed),
        "operation": {
            "type": "search_replace",
            "search": "item-[0-9]",
            "replacement": "entry",
            "match_mode": "regex",
            "occurrence": "all"
        }
    });

    // -- Exec
    let response = execute(dir.path(), args).await?;

    // -- Check
    assert_eq!(response["applied"], true);
    assert_eq!(response["replacements"], 3);
    assert_eq!(
        std::fs::read_to_string(&path)?,
        "entry\nentry\nentry\n",
        "every regex match must be replaced"
    );
    Ok(())
}
