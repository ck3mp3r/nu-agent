use super::*;
use crate::types::{ToolOutput, ToolResultContent};
use agnt_kernel::bus::CancelTx;
use agnt_kernel::{ErrorRecord, ToolErrorKind};

// -- Test Support

/// Register `T` under `tool_name` with the seam's byte budget at `max_bytes`.
pub(super) fn add_tool<T: super::super::BuiltinTool>(
    toolset: &mut rig::tool::ToolSet,
    tool_name: &str,
    description: &str,
    max_bytes: usize,
) -> Result<(), EmptyToolName> {
    let tool_def = ToolDefinition {
        annotations: crate::types::ToolAnnotations::default(),
        name: ToolName::new(tool_name)?,
        description: description.to_string(),
        parameters: serde_json::json!({"type": "object", "properties": {}}),
    };
    toolset.add_dynamic_tool(super::super::make_dynamic_tool::<T>(
        tool_def,
        std::env::temp_dir(),
        max_bytes,
        &CancelTx::new("test", 8),
    ));
    Ok(())
}

pub(super) fn add_failing_tool<T: super::super::BuiltinTool>(
    toolset: &mut rig::tool::ToolSet,
    tool_name: &str,
) -> Result<(), EmptyToolName> {
    add_tool::<T>(toolset, tool_name, "Always fails", 100)
}

/// A builtin handler that answers with two text blocks, so a seam test can see
/// whether the blocks survive the output path.
pub(super) struct TwoTextBlocksTool;

impl super::super::BuiltinTool for TwoTextBlocksTool {
    const NAME: &'static str = "two_text_blocks";

    async fn execute(
        _args: &serde_json::Value,
        _cwd: &Path,
        _cancel: &CancelTx,
    ) -> core::result::Result<ToolOutput, ErrorRecord> {
        let blocks = vec![
            ToolResultContent::text("first block"),
            ToolResultContent::text("second block"),
        ];
        ToolOutput::content(blocks)
            .map_err(|error| ErrorRecord::new(ToolErrorKind::Other, error.to_string()))
    }
}
