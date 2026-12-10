use serde_json::Value as JsonValue;
use std::path::Path;

use super::{ErrorRecord, ToolErrorKind, builtin_tool::BuiltinTool};
use crate::types::ToolOutput;
use agnt_kernel::bus::CancelTx;

#[derive(Debug, serde::Deserialize)]
struct ReadArgs {
    path: String,
    #[serde(default)]
    offset: Option<usize>,
    #[serde(default)]
    limit: Option<usize>,
}

pub struct ReadTool;

impl BuiltinTool for ReadTool {
    const NAME: &'static str = "read";

    async fn execute(
        args: &JsonValue,
        cwd: &Path,
        _cancel: &CancelTx,
    ) -> Result<ToolOutput, ErrorRecord> {
        let args: ReadArgs = serde_json::from_value(args.clone()).map_err(|e| {
            ErrorRecord::new(
                ToolErrorKind::InvalidArgs,
                format!("Invalid read arguments: {e}"),
            )
        })?;

        let resolved_path = super::resolve_fs_path_for_cwd(&args.path, cwd);

        use crate::tools::fs::core::{ReadRequest, read_file};
        let response = read_file(
            &resolved_path,
            ReadRequest {
                offset: args.offset,
                limit: args.limit,
            },
        )
        .map_err(|e| ErrorRecord::new(ToolErrorKind::Other, format!("read failed: {e}")))?;

        Ok(serde_json::json!({
            "path": args.path,
            "content": response.content,
            "total_lines": response.total_lines,
            "offset": response.offset,
            "limit": response.limit,
            "version": response.version,
        })
        .into())
    }
}

#[cfg(test)]
#[path = "../../../test/tools/handler/read.rs"]
mod tests;
