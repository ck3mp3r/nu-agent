//! The structural tool status: the disposition map.
//!
//! No test here reads a result's text: the classification input is the
//! structured disposition. The status the turn settles is recorded in the
//! settle transaction, whose round trip the storage suite covers.

use crate::session::tool_status::{ToolStatus, error_kind_of, settled_outcome, status_of_result};
use crate::types::{ToolExecutionError, ToolExecutionResult, ToolOutput};

pub(crate) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN a rig tool call settles, THE published outcome SHALL carry the rig
/// error's own sentence as `error.message` and no structured payload — the MCP
/// ruling covers every rig failure, a builtin handler's included. A call that
/// produced no result states its classification alone: its reason is the text
/// the model saw, not a sentence.
#[test]
fn test_tool_status_settled_outcome_states_the_failure_sentence() -> Result<()> {
    // -- Setup & Fixtures
    let failure = ToolExecutionResult::failed(ToolExecutionError::other(
        "the MCP server closed the connection",
    ));
    let stopped = ToolExecutionResult::failed(ToolExecutionError::cancelled("the turn stopped"));

    // -- Exec & Check
    let failure_outcome = settled_outcome(&failure, failure.output().render());
    let record = failure_outcome
        .error()
        .ok_or("a failed call must carry its failure record")?;
    assert_eq!(
        outcome_kind(&failure_outcome),
        Some(agnt_kernel::ToolErrorKind::Other)
    );
    assert_eq!(record.message, "the MCP server closed the connection");
    assert_eq!(
        record.details, None,
        "a settled rig failure carries no structured payload"
    );

    let stopped_outcome = settled_outcome(&stopped, stopped.output().render());
    let stopped_record = stopped_outcome
        .error()
        .ok_or("a stopped call must carry its failure record")?;
    assert_eq!(
        outcome_kind(&stopped_outcome),
        Some(agnt_kernel::ToolErrorKind::Cancelled)
    );
    assert_eq!(
        stopped_record.message, "",
        "a call that produced no result states no sentence of its own"
    );
    assert_eq!(stopped_record.details, None);
    Ok(())
}

/// The classification the outcome's own failure record states.
fn outcome_kind(outcome: &agnt_kernel::ToolOutcome) -> Option<agnt_kernel::ToolErrorKind> {
    outcome.error().map(|record| record.kind)
}

/// WHEN a call settles, THE status SHALL come from the structured disposition:
/// a success, a policy skip (the permission denial), a cancelled error kind,
/// and everything else a failure.
#[test]
fn test_tool_status_status_of_result_maps_every_disposition() -> Result<()> {
    // -- Setup & Fixtures
    let cases: Vec<(&str, ToolExecutionResult, ToolStatus)> = vec![
        (
            "success",
            ToolExecutionResult::success(ToolOutput::text("ok")),
            ToolStatus::Success,
        ),
        (
            "cancelled kind",
            ToolExecutionResult::failed(ToolExecutionError::cancelled("stopped")),
            ToolStatus::Cancelled,
        ),
        (
            "runtime failure",
            ToolExecutionResult::failed(ToolExecutionError::other("broke")),
            ToolStatus::Failed,
        ),
        (
            "intentional refusal",
            ToolExecutionResult::failed(ToolExecutionError::refused("no")),
            ToolStatus::Failed,
        ),
        (
            "policy skip (the permission denial)",
            ToolExecutionResult::skipped("denied by policy"),
            ToolStatus::Cancelled,
        ),
    ];

    // -- Exec & Check
    for (label, result, expected) in cases {
        assert_eq!(status_of_result(&result), expected, "{label}");
    }
    Ok(())
}

/// WHEN a call fails with a rig error, THE record SHALL carry the matching
/// enumerated kind — the classification travels as data, so a surface prints
/// what the record says instead of parsing the message.
#[test]
fn test_tool_status_error_kind_of_maps_every_constructible_kind() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        (
            ToolExecutionError::invalid_args("bad args"),
            agnt_kernel::ToolErrorKind::InvalidArgs,
        ),
        (
            ToolExecutionError::timeout("slow"),
            agnt_kernel::ToolErrorKind::Timeout,
        ),
        (
            ToolExecutionError::cancelled("stopped"),
            agnt_kernel::ToolErrorKind::Cancelled,
        ),
        (
            ToolExecutionError::permission_denied("refused"),
            agnt_kernel::ToolErrorKind::PermissionDenied,
        ),
        (
            ToolExecutionError::network("unreachable"),
            agnt_kernel::ToolErrorKind::Network,
        ),
        (
            ToolExecutionError::other("broke"),
            agnt_kernel::ToolErrorKind::Other,
        ),
    ];

    // -- Exec & Check
    for (error, expected) in cases {
        let result = ToolExecutionResult::failed(error);
        let kind = result.error().map(|e| error_kind_of(e.kind()));
        assert_eq!(kind, Some(expected), "a failed call must classify itself");
    }
    Ok(())
}
