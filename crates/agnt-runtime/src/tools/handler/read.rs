use serde_json::Value as JsonValue;
use std::path::Path;

use super::{ErrorRecord, ToolErrorKind, builtin_tool::BuiltinTool};
use crate::tools::fs::core::{numbered_lines, split_lines_preserving_terminators};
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

        let resolved_path = super::resolve_fs_path(&args.path, cwd);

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
    /// the file's total lines, and the token of the window shown — then a blank
    /// line and the content it read, each line numbered from the window's first
    /// line. Line numbers are 1-based: the window runs from the offset to the
    /// offset plus the lines shown, less one. An empty window names its cause in
    /// place of the range.
    ///
    /// The payload is read by parsing it, never by searching its text. Any shape
    /// the handler never produces falls back to the blocks' own face.
    fn model_face(content: &[ToolResultContent]) -> String {
        let Some(payload) = read_shape(content) else {
            return crate::tools::limits::blocks_face(content).unwrap_or_default();
        };
        let lines = split_lines_preserving_terminators(&payload.content);
        let first = payload.offset.unwrap_or(1);
        if lines.is_empty() {
            return payload.empty_window_face(first);
        }
        let last = first.saturating_add(lines.len() - 1);
        let header = format!(
            "{}: lines {first}..{last} of {} (version {})",
            payload.path, payload.total_lines, payload.version
        );
        format!("{header}\n\n{}", numbered_lines(&lines, first))
    }
}

// region:    --- Support

/// The read answer's payload: the path the caller asked for, the window it
/// holds, the token that guards that window, and the file's total line count.
#[derive(Debug, serde::Deserialize)]
struct ReadPayload {
    path: String,
    content: String,
    total_lines: usize,
    version: String,
    #[serde(default)]
    offset: Option<usize>,
    #[serde(default)]
    limit: Option<usize>,
}

impl ReadPayload {
    /// The face of a window that showed no line: the cause, checked in the order
    /// the causes can be told apart.
    fn empty_window_face(&self, first: usize) -> String {
        let total = self.total_lines;
        let cause = if self.offset.is_some_and(|offset| offset > total) {
            format!("offset {first} is past end of file (has {total} lines)")
        } else if self.limit == Some(0) {
            format!("limit 0 requested (has {total} lines)")
        } else if total == 0 {
            "the file is empty".to_string()
        } else {
            return format!("{}: 0 lines shown of {total}", self.path);
        };
        format!("{}: 0 lines shown: {cause}", self.path)
    }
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
