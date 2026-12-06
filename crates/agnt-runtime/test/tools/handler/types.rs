//! `ToolErrorKind` → rig `ToolExecutionError` mapping tests.

use super::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// Every handler error kind maps to the matching rig error kind and the
/// message passes through unchanged.
#[test]
fn test_tools_handler_types_execution_error_for_kind_maps_every_kind() -> Result<()> {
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
        let mapped = execution_error_for_kind(kind, "boom".to_string());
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
fn test_tools_handler_types_execution_error_for_kind_keeps_message_verbatim() -> Result<()> {
    // -- Setup & Fixtures
    let message = "Tool 'grep' timed out after 30s — ünïcode".to_string();

    // -- Exec
    let mapped = execution_error_for_kind(ToolErrorKind::Timeout, message.clone());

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
