use super::*;
use agnt_kernel::{ErrorRecord, ToolErrorKind};

// ================================================================
// Failure-record mapping: the payload rides the model-output face
// ================================================================

/// A builtin handler that always fails carrying a details payload.
struct FailingDetailsTool;

impl super::super::BuiltinTool for FailingDetailsTool {
    const NAME: &'static str = "fail_details";

    async fn execute(
        _args: &serde_json::Value,
        _cwd: &Path,
        _cancel: &agnt_kernel::bus::CancelTx,
    ) -> core::result::Result<crate::types::ToolOutput, ErrorRecord> {
        Err(
            ErrorRecord::new(ToolErrorKind::Other, "boom").with_details(serde_json::json!({
                "stdout": "x".repeat(4000),
            })),
        )
    }
}

/// A builtin handler that always fails without details.
struct FailingPlainTool;

impl super::super::BuiltinTool for FailingPlainTool {
    const NAME: &'static str = "fail_plain";

    async fn execute(
        _args: &serde_json::Value,
        _cwd: &Path,
        _cancel: &agnt_kernel::bus::CancelTx,
    ) -> core::result::Result<crate::types::ToolOutput, ErrorRecord> {
        Err(ErrorRecord::new(ToolErrorKind::Other, "boom"))
    }
}

/// A failure record maps to a rig `ToolExecutionError`. Its sentence is the
/// rig message alone — no concatenation — and a details payload rides the
/// model-output face, truncated like a success payload; a record without one
/// attaches no model output.
#[tokio::test]
async fn dynamic_tool_error_details_table() -> TestResult<()> {
    // -- Setup & Fixtures
    struct Case {
        name: &'static str,
        tool_name: &'static str,
        expects_details: bool,
    }

    let cases = vec![
        Case {
            name: "details are truncated and attached as model output",
            tool_name: "fail_details",
            expects_details: true,
        },
        Case {
            name: "no details attaches no model output",
            tool_name: "fail_plain",
            expects_details: false,
        },
    ];

    let mut toolset = rig::tool::ToolSet::default();
    add_failing_tool::<FailingDetailsTool>(&mut toolset, "fail_details")?;
    add_failing_tool::<FailingPlainTool>(&mut toolset, "fail_plain")?;

    // -- Exec & Check
    for case in cases {
        let mut context = rig::tool::ToolContext::new();
        let result = toolset
            .execute(
                case.tool_name,
                &serde_json::json!({}).to_string(),
                &mut context,
            )
            .await;

        let error = result.error().ok_or("handler error must surface as Err")?;
        assert_eq!(
            error.kind(),
            rig::tool::ToolErrorKind::Other,
            "case '{}': kind",
            case.name
        );
        assert_eq!(
            error.message(),
            "boom",
            "case '{}': the sentence stays the message, with no payload appended",
            case.name
        );
        // rig makes every explicit constructor's message model-visible, so a
        // record with no payload presents its sentence alone — no concatenation
        // marks a failure that carried no details.
        let feedback = error
            .model_feedback()
            .ok_or("a failure record must present its sentence to the model")?;
        if case.expects_details {
            assert!(
                feedback.contains("[output truncated:"),
                "case '{}': the attached payload must be truncated, got: {feedback}",
                case.name
            );
            assert!(
                feedback.starts_with("{\"stdout\":\"xxx"),
                "case '{}': the attached payload must be the serialized details, got: {feedback}",
                case.name
            );
            assert!(
                !feedback.contains(&"x".repeat(2000)),
                "case '{}': the attached payload must not carry the full untruncated JSON",
                case.name
            );
        } else {
            assert_eq!(
                feedback, "boom",
                "case '{}': a details-less record presents its sentence alone",
                case.name
            );
        }
    }
    Ok(())
}

// ================================================================
// Failure-record kind mapping: ToolErrorKind → rig ToolErrorKind
// ================================================================

/// Define a builtin handler that always fails with the given kind.
macro_rules! failing_kind_tool {
    ($struct_name:ident, $tool_name:literal, $kind:expr) => {
        struct $struct_name;

        impl super::super::BuiltinTool for $struct_name {
            const NAME: &'static str = $tool_name;

            async fn execute(
                _args: &serde_json::Value,
                _cwd: &Path,
                _cancel: &agnt_kernel::bus::CancelTx,
            ) -> core::result::Result<crate::types::ToolOutput, ErrorRecord> {
                Err(ErrorRecord::new($kind, "boom"))
            }
        }
    };
}

failing_kind_tool!(
    FailingValidationTool,
    "fail_validation",
    ToolErrorKind::InvalidArgs
);
failing_kind_tool!(FailingTimeoutTool, "fail_timeout", ToolErrorKind::Timeout);
failing_kind_tool!(
    FailingCancelledTool,
    "fail_cancelled",
    ToolErrorKind::Cancelled
);
failing_kind_tool!(
    FailingNotFoundTool,
    "fail_not_found",
    ToolErrorKind::NotFound
);
failing_kind_tool!(
    FailingAuthorizationTool,
    "fail_authorization",
    ToolErrorKind::PermissionDenied
);
failing_kind_tool!(
    FailingRateLimitedTool,
    "fail_rate_limited",
    ToolErrorKind::RateLimited
);
failing_kind_tool!(
    FailingProviderTool,
    "fail_provider",
    ToolErrorKind::Provider
);
failing_kind_tool!(
    FailingTransportTool,
    "fail_transport",
    ToolErrorKind::Network
);
failing_kind_tool!(FailingUnknownTool, "fail_unknown", ToolErrorKind::Other);
// `Denied` is the one kind rig carries no constructor for: the frozen table
// routes it to `Other`, and that routing is pinned here rather than left to
// drift.
failing_kind_tool!(FailingDeniedTool, "fail_denied", ToolErrorKind::Denied);

/// A handler whose failure carries a contract payload beside its sentence.
struct FailingValidationDetailsTool;

impl super::super::BuiltinTool for FailingValidationDetailsTool {
    const NAME: &'static str = "fail_validation_details";

    async fn execute(
        _args: &serde_json::Value,
        _cwd: &Path,
        _cancel: &agnt_kernel::bus::CancelTx,
    ) -> core::result::Result<crate::types::ToolOutput, ErrorRecord> {
        Err(ErrorRecord::new(ToolErrorKind::InvalidArgs, "boom")
            .with_details(serde_json::json!({ "stdout": "x".repeat(4000) })))
    }
}

/// Every failure-record kind maps to the matching rig error kind, on both the
/// details-less and the details-carrying path, and the sentence travels alone.
#[tokio::test]
async fn dynamic_tool_error_kind_mapping_table() -> TestResult<()> {
    // -- Setup & Fixtures
    let cases: Vec<(&str, rig::tool::ToolErrorKind, bool)> = vec![
        (
            "fail_validation",
            rig::tool::ToolErrorKind::InvalidArgs,
            false,
        ),
        ("fail_timeout", rig::tool::ToolErrorKind::Timeout, false),
        ("fail_cancelled", rig::tool::ToolErrorKind::Cancelled, false),
        ("fail_not_found", rig::tool::ToolErrorKind::Other, false),
        (
            "fail_authorization",
            rig::tool::ToolErrorKind::PermissionDenied,
            false,
        ),
        ("fail_rate_limited", rig::tool::ToolErrorKind::Other, false),
        ("fail_provider", rig::tool::ToolErrorKind::Other, false),
        ("fail_transport", rig::tool::ToolErrorKind::Network, false),
        ("fail_unknown", rig::tool::ToolErrorKind::Other, false),
        ("fail_denied", rig::tool::ToolErrorKind::Other, false),
        (
            "fail_validation_details",
            rig::tool::ToolErrorKind::InvalidArgs,
            true,
        ),
    ];

    let mut toolset = rig::tool::ToolSet::default();
    add_failing_tool::<FailingValidationTool>(&mut toolset, "fail_validation")?;
    add_failing_tool::<FailingTimeoutTool>(&mut toolset, "fail_timeout")?;
    add_failing_tool::<FailingCancelledTool>(&mut toolset, "fail_cancelled")?;
    add_failing_tool::<FailingNotFoundTool>(&mut toolset, "fail_not_found")?;
    add_failing_tool::<FailingAuthorizationTool>(&mut toolset, "fail_authorization")?;
    add_failing_tool::<FailingRateLimitedTool>(&mut toolset, "fail_rate_limited")?;
    add_failing_tool::<FailingProviderTool>(&mut toolset, "fail_provider")?;
    add_failing_tool::<FailingTransportTool>(&mut toolset, "fail_transport")?;
    add_failing_tool::<FailingUnknownTool>(&mut toolset, "fail_unknown")?;
    add_failing_tool::<FailingDeniedTool>(&mut toolset, "fail_denied")?;
    add_failing_tool::<FailingValidationDetailsTool>(&mut toolset, "fail_validation_details")?;

    // -- Exec & Check
    for (tool_name, expected_kind, expects_details) in cases {
        let mut context = rig::tool::ToolContext::new();
        let result = toolset
            .execute(tool_name, &serde_json::json!({}).to_string(), &mut context)
            .await;

        let error = result.error().ok_or("handler error must surface as Err")?;
        assert_eq!(
            error.kind(),
            expected_kind,
            "failure-record kind for {tool_name} must map to the matching rig kind"
        );
        assert_eq!(
            error.message(),
            "boom",
            "the sentence must travel alone for {tool_name}"
        );
        if expects_details {
            let feedback = error
                .model_feedback()
                .ok_or("model output must be attached for a details-carrying record")?;
            assert!(
                feedback.contains("[output truncated:"),
                "the attached payload must be truncated for {tool_name}"
            );
        }
    }
    Ok(())
}
