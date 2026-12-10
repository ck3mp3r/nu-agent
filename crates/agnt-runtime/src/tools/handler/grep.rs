use serde_json::Value as JsonValue;
use std::path::Path;

use super::{ErrorRecord, ToolErrorKind, builtin_tool::BuiltinTool};
use crate::types::{ToolOutput, ToolResultContent};
use agnt_kernel::bus::CancelTx;

#[derive(Debug, serde::Deserialize)]
struct GrepArgs {
    pattern: String,
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    glob: Option<String>,
    #[serde(default)]
    case_insensitive: bool,
    #[serde(default)]
    max_results: Option<usize>,
}

pub struct GrepTool;

impl BuiltinTool for GrepTool {
    const NAME: &'static str = "grep";

    async fn execute(
        args: &JsonValue,
        cwd: &Path,
        _cancel: &CancelTx,
    ) -> Result<ToolOutput, ErrorRecord> {
        let args: GrepArgs = serde_json::from_value(args.clone()).map_err(|e| {
            ErrorRecord::new(
                ToolErrorKind::InvalidArgs,
                format!("Invalid grep arguments: {e}"),
            )
        })?;
        let search_path = if let Some(p) = args.path {
            super::resolve_fs_path_for_cwd(&p, cwd)
        } else {
            cwd.to_path_buf()
        };
        let response = dispatch_grep(
            &args.pattern,
            &search_path,
            args.glob.as_deref(),
            args.case_insensitive,
            args.max_results.unwrap_or(200),
        )?;
        Ok(response.into())
    }

    /// The call's face is one `{file}:{line}: {content}` per match, then the
    /// count line; a truncated answer names the truncation on the count line.
    ///
    /// The payload is read by parsing it, never by searching its text. Any shape
    /// the handler never produces falls back to the blocks' own face.
    fn model_face(content: &[ToolResultContent]) -> String {
        let Some(payload) = grep_shape(content) else {
            return crate::tools::limits::blocks_face(content).unwrap_or_default();
        };
        let mut lines: Vec<String> = payload
            .matches
            .iter()
            .map(|hit| format!("{}:{}: {}", hit.file, hit.line, hit.content))
            .collect();
        let count = format!("{} matches", payload.total);
        lines.push(if payload.truncated {
            format!("{count}, truncated")
        } else {
            count
        });
        lines.join("\n")
    }
}

fn dispatch_grep(
    pattern: &str,
    search_path: &std::path::Path,
    glob_filter: Option<&str>,
    case_insensitive: bool,
    max_results: usize,
) -> Result<serde_json::Value, ErrorRecord> {
    use ignore::WalkBuilder;
    use regex::RegexBuilder;

    let regex = RegexBuilder::new(pattern)
        .case_insensitive(case_insensitive)
        .build()
        .map_err(|e| {
            ErrorRecord::new(
                ToolErrorKind::InvalidArgs,
                format!("Invalid regex pattern: {e}"),
            )
        })?;

    let mut walk = WalkBuilder::new(search_path);
    walk.standard_filters(true);

    if let Some(glob) = glob_filter {
        let mut ob = ignore::overrides::OverrideBuilder::new(search_path);
        ob.add(glob).map_err(|e| {
            ErrorRecord::new(
                ToolErrorKind::InvalidArgs,
                format!("Invalid glob filter: {e}"),
            )
        })?;
        let overrides = ob.build().map_err(|e| {
            ErrorRecord::new(
                ToolErrorKind::Other,
                format!("Failed to build glob filter: {e}"),
            )
        })?;
        walk.overrides(overrides);
    }

    let mut matches: Vec<serde_json::Value> = Vec::new();
    let mut truncated = false;

    'outer: for result in walk.build() {
        let entry = match result {
            Ok(e) => e,
            Err(_) => continue,
        };
        if entry.file_type().is_some_and(|ft| ft.is_dir()) {
            continue;
        }
        let path = entry.path();
        let content = match std::fs::read_to_string(path) {
            Ok(c) => c,
            Err(_) => continue,
        };
        for (idx, line) in content.lines().enumerate() {
            if regex.is_match(line) {
                if matches.len() >= max_results {
                    truncated = true;
                    break 'outer;
                }
                let rel = path.strip_prefix(search_path).unwrap_or(path);
                matches.push(serde_json::json!({
                    "file": rel.to_string_lossy(),
                    "line": idx + 1,
                    "content": line,
                }));
            }
        }
    }

    let total = matches.len();
    Ok(serde_json::json!({
        "matches": matches,
        "total": total,
        "truncated": truncated,
    }))
}

// region:    --- Support

/// One matched line: the file it sits in, its 1-based line number, and the line
/// itself.
#[derive(Debug, serde::Deserialize)]
struct GrepHit {
    file: String,
    line: usize,
    content: String,
}

/// The grep answer's payload: the matched lines, how many there are, and whether
/// the cap stopped the walk before the search ran out.
#[derive(Debug, serde::Deserialize)]
struct GrepPayload {
    matches: Vec<GrepHit>,
    total: usize,
    truncated: bool,
}

/// Parse the one JSON block into the handler's answer shape; any other shape is
/// `None`.
fn grep_shape(content: &[ToolResultContent]) -> Option<GrepPayload> {
    let [ToolResultContent::Json { value }] = content else {
        return None;
    };
    serde_json::from_value(value.clone()).ok()
}

// endregion: --- Support

#[cfg(test)]
#[path = "../../../test/tools/handler/grep.rs"]
mod tests;
