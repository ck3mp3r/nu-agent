use super::super::ToolBudget;
use super::*;
use crate::types::{ToolOutput, ToolResultContent};
use agnt_kernel::bus::CancelTx;
use agnt_kernel::{ErrorRecord, ToolErrorKind};

// -- Test Support

/// The budget handle a registration reads: `max_bytes` text cap, the image
/// caps at the config defaults.
pub(super) fn text_budget(max_bytes: usize) -> ToolBudget {
    ToolBudget::from_config(&crate::config::Config {
        max_tool_result_bytes: Some(max_bytes),
        ..crate::config::Config::default()
    })
}

/// Register `T` under `tool_name` with the seam's byte budget at `max_bytes`,
/// running in the temp directory.
pub(super) fn add_tool<T: super::super::BuiltinTool>(
    toolset: &mut rig::tool::ToolSet,
    tool_name: &str,
    description: &str,
    max_bytes: usize,
) -> Result<(), EmptyToolName> {
    add_tool_in::<T>(
        toolset,
        tool_name,
        description,
        &std::env::temp_dir(),
        max_bytes,
    )
}

/// Register `T` under `tool_name` with the seam's byte budget at `max_bytes`,
/// running in `cwd`.
pub(super) fn add_tool_in<T: super::super::BuiltinTool>(
    toolset: &mut rig::tool::ToolSet,
    tool_name: &str,
    description: &str,
    cwd: &Path,
    max_bytes: usize,
) -> Result<(), EmptyToolName> {
    add_tool_with_budget_in::<T>(toolset, tool_name, description, cwd, text_budget(max_bytes))
}

/// Register `T` under `tool_name` with `budget` as its live handle, running in
/// the temp directory.
pub(super) fn add_tool_with_budget<T: super::super::BuiltinTool>(
    toolset: &mut rig::tool::ToolSet,
    tool_name: &str,
    description: &str,
    budget: ToolBudget,
) -> Result<(), EmptyToolName> {
    add_tool_with_budget_in::<T>(
        toolset,
        tool_name,
        description,
        &std::env::temp_dir(),
        budget,
    )
}

fn add_tool_with_budget_in<T: super::super::BuiltinTool>(
    toolset: &mut rig::tool::ToolSet,
    tool_name: &str,
    description: &str,
    cwd: &Path,
    budget: ToolBudget,
) -> Result<(), EmptyToolName> {
    toolset.add_dynamic_tool(super::super::make_dynamic_tool::<T>(
        tool_def(tool_name, description)?,
        cwd.to_path_buf(),
        budget,
        &CancelTx::new("test", 8),
    ));
    Ok(())
}

/// Register blocking tool `T` under `tool_name` with the seam's byte budget at
/// `max_bytes`, running in `cwd`.
pub(super) fn add_blocking_tool_in<T: super::super::BlockingTool>(
    toolset: &mut rig::tool::ToolSet,
    tool_name: &str,
    description: &str,
    cwd: &Path,
    max_bytes: usize,
) -> Result<(), EmptyToolName> {
    toolset.add_dynamic_tool(super::super::make_blocking_tool::<T>(
        tool_def(tool_name, description)?,
        cwd.to_path_buf(),
        text_budget(max_bytes),
        &CancelTx::new("test", 8),
    ));
    Ok(())
}

/// Register grammar tool `T` under `tool_name` with the seam's byte budget at
/// `max_bytes`, against empty grammar stores.
pub(super) fn add_grammar_tool<T: super::super::GrammarTool>(
    toolset: &mut rig::tool::ToolSet,
    tool_name: &str,
    description: &str,
    max_bytes: usize,
) -> Result<(), EmptyToolName> {
    toolset.add_dynamic_tool(super::super::make_grammar_tool::<T>(
        tool_def(tool_name, description)?,
        std::env::temp_dir(),
        text_budget(max_bytes),
        &CancelTx::new("test", 8),
        std::sync::Arc::new(super::super::GrammarStores::default()),
    ));
    Ok(())
}

fn tool_def(tool_name: &str, description: &str) -> Result<ToolDefinition, EmptyToolName> {
    Ok(ToolDefinition {
        annotations: crate::types::ToolAnnotations::default(),
        name: ToolName::new(tool_name)?,
        description: description.to_string(),
        parameters: serde_json::json!({"type": "object", "properties": {}}),
    })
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

/// A grammar handler whose face names the call's arguments as well as the
/// content, so a seam test can see whether the maker hands the face both.
pub(super) struct ArgumentFaceGrammarTool;

impl super::super::GrammarTool for ArgumentFaceGrammarTool {
    const NAME: &'static str = "argument_face";

    fn run(
        _args: &serde_json::Value,
        _cwd: &Path,
        _stop: &super::super::CancelProbe,
        _stores: &super::super::GrammarStores,
    ) -> core::result::Result<ToolOutput, ErrorRecord> {
        Ok(serde_json::json!({"seen": true}).into())
    }

    fn model_face(args: &serde_json::Value, content: &[ToolResultContent]) -> String {
        let mode = args["mode"].as_str().unwrap_or("no-mode");
        format!(
            "{mode} {}",
            crate::tools::limits::blocks_face(content).unwrap_or_default()
        )
    }
}
