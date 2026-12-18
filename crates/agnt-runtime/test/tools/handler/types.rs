//! `ToolErrorKind` → rig `ToolExecutionError` mapping tests.

use super::*;
use rig::tool::ToolExecutionError;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// Every handler error kind maps to the matching rig error kind and the
/// message passes through unchanged.
#[test]
fn test_tools_handler_types_for_kind_maps_every_kind() -> Result<()> {
    // -- Setup & Fixtures
    let cases: Vec<(ToolErrorKind, rig::tool::ToolErrorKind)> = vec![
        (
            ToolErrorKind::InvalidArgs,
            rig::tool::ToolErrorKind::InvalidArgs,
        ),
        (ToolErrorKind::Timeout, rig::tool::ToolErrorKind::Timeout),
        (
            ToolErrorKind::PermissionDenied,
            rig::tool::ToolErrorKind::PermissionDenied,
        ),
        (ToolErrorKind::Network, rig::tool::ToolErrorKind::Network),
        (ToolErrorKind::NotFound, rig::tool::ToolErrorKind::Other),
        (ToolErrorKind::RateLimited, rig::tool::ToolErrorKind::Other),
        (ToolErrorKind::Provider, rig::tool::ToolErrorKind::Other),
        (ToolErrorKind::Other, rig::tool::ToolErrorKind::Other),
        (
            ToolErrorKind::ToolResultError,
            rig::tool::ToolErrorKind::Other,
        ),
        (ToolErrorKind::Denied, rig::tool::ToolErrorKind::Other),
        // A not-run call maps to rig's cancelled kind: the transcript's not-run
        // class (`NOT_RUN_ERROR_KINDS`) reads this kind name, so the live row
        // finishes ⊘ exactly as the replayed row does.
        (
            ToolErrorKind::Cancelled,
            rig::tool::ToolErrorKind::Cancelled,
        ),
    ];

    // -- Exec & Check
    for (kind, expected) in cases {
        let mapped = ToolExecutionError::for_kind(kind, "boom".to_string());
        assert_eq!(
            mapped.kind(),
            expected,
            "kind {kind:?} must map to the matching rig kind"
        );
        assert_eq!(
            mapped.message(),
            "boom",
            "kind {kind:?} must pass the message through unchanged"
        );
    }
    Ok(())
}

/// The mapping keeps the message byte-identical, including punctuation and
/// non-ASCII text.
#[test]
fn test_tools_handler_types_for_kind_keeps_message_verbatim() -> Result<()> {
    // -- Setup & Fixtures
    let message = "Tool 'grep' timed out after 30s — ünïcode".to_string();

    // -- Exec
    let mapped = ToolExecutionError::for_kind(ToolErrorKind::Timeout, message.clone());

    // -- Check
    assert_eq!(mapped.kind(), rig::tool::ToolErrorKind::Timeout);
    assert_eq!(mapped.message(), message);
    Ok(())
}

/// A failure record routes through the same frozen table, one kind at a time:
/// `Denied` is the sole kind rig carries no constructor for, so it rides
/// `Other` — the routing the table has always stated.
#[test]
fn test_tools_handler_types_into_execution_error_maps_every_kind() -> Result<()> {
    // -- Setup & Fixtures
    let cases: Vec<(ToolErrorKind, rig::tool::ToolErrorKind)> = vec![
        (
            ToolErrorKind::InvalidArgs,
            rig::tool::ToolErrorKind::InvalidArgs,
        ),
        (ToolErrorKind::Timeout, rig::tool::ToolErrorKind::Timeout),
        (
            ToolErrorKind::PermissionDenied,
            rig::tool::ToolErrorKind::PermissionDenied,
        ),
        (ToolErrorKind::Network, rig::tool::ToolErrorKind::Network),
        (ToolErrorKind::NotFound, rig::tool::ToolErrorKind::Other),
        (ToolErrorKind::RateLimited, rig::tool::ToolErrorKind::Other),
        (ToolErrorKind::Provider, rig::tool::ToolErrorKind::Other),
        (ToolErrorKind::Other, rig::tool::ToolErrorKind::Other),
        (
            ToolErrorKind::ToolResultError,
            rig::tool::ToolErrorKind::Other,
        ),
        (ToolErrorKind::Denied, rig::tool::ToolErrorKind::Other),
        (
            ToolErrorKind::Cancelled,
            rig::tool::ToolErrorKind::Cancelled,
        ),
    ];

    // -- Exec & Check
    for (kind, expected) in cases {
        let mapped = ErrorRecord::new(kind, "boom").into_execution_error(0)?;
        assert_eq!(
            mapped.kind(),
            expected,
            "record kind {kind:?} must map to the matching rig kind"
        );
        assert_eq!(
            mapped.message(),
            "boom",
            "record kind {kind:?} must state its sentence alone"
        );
        // No payload: the model sees the sentence alone — the presentation
        // rig's own constructor states, with nothing concatenated onto it.
        assert_eq!(
            mapped.model_feedback(),
            Some("boom"),
            "record kind {kind:?} presents its sentence alone to the model"
        );
    }
    Ok(())
}

/// A payload that is a non-empty list of strings is already the model's face:
/// one text block per element, in array order, with no JSON envelope around it.
#[test]
fn test_tools_handler_types_into_execution_error_attaches_string_array_blocks() -> Result<()> {
    // -- Setup & Fixtures
    let record = ErrorRecord::new(ToolErrorKind::Other, "command exited with code 3").with_details(
        serde_json::json!(["out-line\n", "err-line\n", "Exit code: 3"]),
    );

    // -- Exec
    let mapped = record.into_execution_error(0)?;

    // -- Check
    assert_eq!(mapped.kind(), rig::tool::ToolErrorKind::Other);
    assert_eq!(
        mapped.message(),
        "command exited with code 3",
        "the sentence stays the operator-facing diagnostic"
    );
    let blocks = mapped.model_output().as_content();
    assert_eq!(
        blocks.len(),
        3,
        "one block per payload element, got: {blocks:?}"
    );
    let texts: Vec<&str> = blocks
        .iter()
        .map(|block| block.as_text())
        .collect::<Option<Vec<_>>>()
        .ok_or("every block must be text")?;
    assert_eq!(
        texts,
        ["out-line\n", "err-line\n", "Exit code: 3"],
        "the blocks keep the payload order"
    );
    Ok(())
}

/// An over-budget string-array payload is truncated through the shared block
/// budget, so the model gets plain text plus the recovery note instead of an
/// escaped JSON string.
#[test]
fn test_tools_handler_types_into_execution_error_truncates_string_array() -> Result<()> {
    // -- Setup & Fixtures
    let budget = 16;
    let payload = serde_json::json!(["x".repeat(200), "Exit code: 1"]);
    let record =
        ErrorRecord::new(ToolErrorKind::Other, "command exited with code 1").with_details(payload);

    // -- Exec
    let mapped = record.into_execution_error(budget)?;

    // -- Check
    let blocks = mapped.model_output().as_content();
    assert_eq!(
        blocks.len(),
        1,
        "a truncated face is one text block, got: {blocks:?}"
    );
    let face = mapped
        .model_feedback()
        .ok_or("a truncated face must be text")?;
    assert!(
        face.starts_with(&"x".repeat(budget)),
        "the budget keeps the first bytes, got: {face:?}"
    );
    assert!(
        face.contains("[output truncated:"),
        "the recovery note must follow, got: {face:?}"
    );
    assert!(
        !face.contains("\"Exit code: 1\""),
        "the face must not be a serialized JSON array, got: {face:?}"
    );
    Ok(())
}

/// Any other payload shape keeps the JSON serialization path: an object, an
/// empty array, and a bare scalar are each one text block of serialized JSON.
#[test]
fn test_tools_handler_types_into_execution_error_keeps_json_for_other_payloads() -> Result<()> {
    // -- Setup & Fixtures
    let cases: Vec<(&str, serde_json::Value, &str)> = vec![
        (
            "object",
            serde_json::json!({"stdout": "o"}),
            "{\"stdout\":\"o\"}",
        ),
        ("empty array", serde_json::json!([]), "[]"),
        ("scalar", serde_json::json!(7), "7"),
    ];

    // -- Exec & Check
    for (name, payload, expected) in cases {
        let record = ErrorRecord::new(ToolErrorKind::Other, "boom").with_details(payload);
        let mapped = record.into_execution_error(0)?;
        assert_eq!(
            mapped.model_feedback(),
            Some(expected),
            "case '{name}': the payload serializes to JSON, unchanged"
        );
        assert_eq!(
            mapped.model_output().as_content().len(),
            1,
            "case '{name}': the JSON face is one block"
        );
    }
    Ok(())
}
