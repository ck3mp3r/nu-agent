use serde_json::Value as JsonValue;
use std::path::Path;

use super::{ErrorRecord, ToolErrorKind, builtin_tool::BuiltinTool};
use crate::types::{ToolOutput, ToolResultContent};
use agnt_kernel::bus::CancelTx;

#[derive(Debug, serde::Deserialize)]
struct GlobArgs {
    pattern: String,
    #[serde(default)]
    path: Option<String>,
}

pub struct GlobTool;

impl BuiltinTool for GlobTool {
    const NAME: &'static str = "glob";

    async fn execute(
        args: &JsonValue,
        cwd: &Path,
        _cancel: &CancelTx,
    ) -> Result<ToolOutput, ErrorRecord> {
        let args: GlobArgs = serde_json::from_value(args.clone()).map_err(|e| {
            ErrorRecord::new(
                ToolErrorKind::InvalidArgs,
                format!("Invalid glob arguments: {e}"),
            )
        })?;
        let search_path = if let Some(p) = args.path {
            super::resolve_fs_path_for_cwd(&p, cwd)
        } else {
            cwd.to_path_buf()
        };
        Ok(dispatch_glob(&args.pattern, &search_path)?.into())
    }

    /// The call's face is one matched path per line, then the count line; a
    /// search with no match answers the count line alone.
    ///
    /// The payload is read by parsing it, never by searching its text. Any shape
    /// the handler never produces falls back to the blocks' own face.
    fn model_face(content: &[ToolResultContent]) -> String {
        let Some(payload) = glob_shape(content) else {
            return crate::tools::limits::blocks_face(content).unwrap_or_default();
        };
        let mut lines = payload.matches;
        lines.push(format!("{} matches", payload.total));
        lines.join("\n")
    }
}

fn dispatch_glob(
    pattern: &str,
    search_path: &std::path::Path,
) -> Result<serde_json::Value, ErrorRecord> {
    use ignore::WalkBuilder;
    use ignore::overrides::OverrideBuilder;

    let mut ob = OverrideBuilder::new(search_path);
    ob.add(pattern).map_err(|e| {
        ErrorRecord::new(
            ToolErrorKind::InvalidArgs,
            format!("Invalid glob pattern: {e}"),
        )
    })?;
    let overrides = ob.build().map_err(|e| {
        ErrorRecord::new(ToolErrorKind::Other, format!("Failed to build glob: {e}"))
    })?;

    let mut matches: Vec<String> = Vec::new();

    for result in WalkBuilder::new(search_path)
        .standard_filters(true)
        .overrides(overrides)
        .build()
    {
        let entry = match result {
            Ok(e) => e,
            Err(_) => continue,
        };
        if entry.file_type().is_some_and(|ft| ft.is_dir()) {
            continue;
        }
        let rel = entry
            .path()
            .strip_prefix(search_path)
            .unwrap_or(entry.path());
        matches.push(rel.to_string_lossy().into_owned());
    }

    matches.sort();
    let total = matches.len();
    Ok(serde_json::json!({
        "matches": matches,
        "total": total,
    }))
}

// region:    --- Support

/// The glob answer's payload: the matched paths, relative to the search root,
/// and how many there are.
#[derive(Debug, serde::Deserialize)]
struct GlobPayload {
    matches: Vec<String>,
    total: usize,
}

/// Parse the one JSON block into the handler's answer shape; any other shape is
/// `None`.
fn glob_shape(content: &[ToolResultContent]) -> Option<GlobPayload> {
    let [ToolResultContent::Json { value }] = content else {
        return None;
    };
    serde_json::from_value(value.clone()).ok()
}

// endregion: --- Support

#[cfg(test)]
#[path = "../../../test/tools/handler/glob.rs"]
mod tests;
