use serde_json::Value as JsonValue;
use std::path::Path;

use super::{ErrorRecord, ToolErrorKind, builtin_tool::BuiltinTool};
use crate::types::{ToolOutput, ToolResultContent};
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

        if args.offset == Some(0) {
            return Err(ErrorRecord::new(
                ToolErrorKind::InvalidArgs,
                "Invalid read arguments: offset must be 1 or greater (line numbers are 1-based); omit offset to start at the first line",
            ));
        }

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

    /// The call's face is the window header — the path, the shown line range,
    /// and the file's total lines — then a blank line and the content it read.
    /// Line numbers are 1-based: the window runs from the offset to the offset
    /// plus the lines shown, less one. An empty window names its cause in place
    /// of the range.
    ///
    /// The payload is read by parsing it, never by searching its text. Any shape
    /// the handler never produces falls back to the blocks' own face.
    fn model_face(content: &[ToolResultContent]) -> String {
        let Some(payload) = read_shape(content) else {
            return crate::tools::limits::blocks_face(content).unwrap_or_default();
        };
        let first = payload.offset.unwrap_or(1);
        let shown = payload.content.lines().count();
        if shown == 0 {
            return empty_window_face(&payload, first);
        }
        let last = first.saturating_add(shown - 1);
        let header = format!(
            "{}: lines {first}..{last} of {}",
            payload.path, payload.total_lines
        );
        format!("{header}\n\n{}", payload.content)
    }
}

// region:    --- Support

/// The read answer's payload: the path the caller asked for, the window it
/// holds, and the file's total line count.
#[derive(Debug, serde::Deserialize)]
struct ReadPayload {
    path: String,
    content: String,
    total_lines: usize,
    #[serde(default)]
    offset: Option<usize>,
    #[serde(default)]
    limit: Option<usize>,
}

/// The face of a window that showed no line: the cause, checked in the order
/// the causes can be told apart.
fn empty_window_face(payload: &ReadPayload, first: usize) -> String {
    let total = payload.total_lines;
    let cause = if payload.offset.is_some_and(|offset| offset > total) {
        format!("offset {first} is past end of file (has {total} lines)")
    } else if payload.limit == Some(0) {
        format!("limit 0 requested (has {total} lines)")
    } else if total == 0 {
        "the file is empty".to_string()
    } else {
        return format!("{}: 0 lines shown of {total}", payload.path);
    };
    format!("{}: 0 lines shown: {cause}", payload.path)
}

/// Parse the one JSON block into the handler's answer shape; any other shape is
/// `None`.
fn read_shape(content: &[ToolResultContent]) -> Option<ReadPayload> {
    let [ToolResultContent::Json { value }] = content else {
        return None;
    };
    serde_json::from_value(value.clone()).ok()
}

// endregion: --- Support

#[cfg(test)]
#[path = "../../../test/tools/handler/read.rs"]
mod tests;
