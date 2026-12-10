use serde_json::Value as JsonValue;
use std::path::Path;

use super::{ErrorRecord, ToolErrorKind, builtin_tool::BuiltinTool};
use crate::types::ToolOutput;
use agnt_kernel::bus::CancelTx;

#[derive(Debug, serde::Deserialize)]
struct SkillArgs {
    name: String,
}

pub struct SkillTool;

impl BuiltinTool for SkillTool {
    const NAME: &'static str = "skill";

    async fn execute(
        args: &JsonValue,
        cwd: &Path,
        _cancel: &CancelTx,
    ) -> Result<ToolOutput, ErrorRecord> {
        let args: SkillArgs = serde_json::from_value(args.clone()).map_err(|e| {
            ErrorRecord::new(
                ToolErrorKind::InvalidArgs,
                format!("Invalid skill arguments: {e}"),
            )
        })?;

        let resolved =
            crate::protocol::skills::resolve_explicit_skill_request_for_cwd(cwd, &args.name)
                .map_err(|e| {
                    ErrorRecord::new(
                        ToolErrorKind::InvalidArgs,
                        format!("skill resolution failed: {e}"),
                    )
                })?;

        let payload = match resolved {
            Some(resolved) => serde_json::json!({
                "name": resolved.name,
                "source": resolved.source.label(),
                "path": resolved.path,
                "content": resolved.content,
            }),
            None => serde_json::json!({
                "name": args.name,
                "found": false,
            }),
        };

        Ok(payload.into())
    }
}

#[cfg(test)]
#[path = "../../../test/tools/handler/skill.rs"]
mod tests;
