//! The ask record a permission gate draws.

// region:    --- Support

/// An ask record: the data a gate draws, minted where the gate's data lives.
pub(crate) fn gate_ask(
    tool: &str,
    shows_preview: bool,
    preview: Option<String>,
) -> agnt_kernel::PermissionRecord {
    use agnt_kernel::{PermissionRecord, RequestId, ToolCall};
    use agnt_runtime::tools::handler::ToolSource;

    PermissionRecord::Requested {
        request_id: RequestId::mint(),
        call: ToolCall::new(tool, ToolSource::Builtin, "{\"path\":\"a.txt\"}"),
        rule_identity: "edit:ask".to_string(),
        scope: "call".to_string(),
        pattern: "*".to_string(),
        target_field: None,
        mode: None,
        summary: "{\"path\":\"a.txt\"}".to_string(),
        shows_preview,
        preview,
    }
}

// endregion: --- Support
