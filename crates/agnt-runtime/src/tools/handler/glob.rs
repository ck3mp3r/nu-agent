use super::builtin_tool::{BlockingTool, CancelProbe};
use super::{ErrorRecord, ToolErrorKind};
use crate::types::{ToolOutput, ToolResultContent};
#[derive(Debug, serde::Deserialize)]
struct GlobArgs {
    pattern: String,
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    include_ignored: bool,
    #[serde(default)]
    max_results: Option<usize>,
}

pub struct GlobTool;

impl BlockingTool for GlobTool {
    const NAME: &'static str = "glob";

    fn run(
        args: &serde_json::Value,
        cwd: &std::path::Path,
        stop: &CancelProbe,
    ) -> Result<ToolOutput, ErrorRecord> {
        let args: GlobArgs = serde_json::from_value(args.clone()).map_err(|e| {
            ErrorRecord::new(
                ToolErrorKind::InvalidArgs,
                format!("Invalid glob arguments: {e}"),
            )
        })?;
        let search_path = if let Some(p) = args.path {
            super::resolve_fs_path(&p, cwd)
        } else {
            cwd.to_path_buf()
        };
        Ok(dispatch_glob(
            &args.pattern,
            &search_path,
            args.include_ignored,
            args.max_results.unwrap_or(1000),
            stop,
        )?
        .into())
    }

    /// The call's face is one matched path per line, then the count line; a
    /// truncated answer names the truncation on the count line.
    ///
    /// The payload is read by parsing it, never by searching its text. Any shape
    /// the handler never produces falls back to the blocks' own face.
    fn model_face(content: &[ToolResultContent]) -> String {
        let Some(payload) = glob_shape(content) else {
            return crate::tools::limits::blocks_face(content).unwrap_or_default();
        };
        let mut lines = payload.matches;
        let count = format!("{} matches", payload.total);
        lines.push(if payload.truncated {
            format!("{count}, truncated")
        } else {
            count
        });
        lines.join("\n")
    }
}

fn dispatch_glob(
    pattern: &str,
    search_path: &std::path::Path,
    include_ignored: bool,
    max_results: usize,
    stop: &CancelProbe,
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
    let selector = ob.build().map_err(|e| {
        ErrorRecord::new(ToolErrorKind::Other, format!("Failed to build glob: {e}"))
    })?;

    let mut matches: Vec<String> = Vec::new();
    let mut truncated = false;

    'walk: for result in WalkBuilder::new(search_path)
        .standard_filters(!include_ignored)
        // An ignore file applies outside a git repository too.
        .require_git(false)
        .build()
    {
        if stop.stop() {
            return Err(ErrorRecord::new(
                ToolErrorKind::Cancelled,
                "glob cancelled by user",
            ));
        }
        let entry = match result {
            Ok(e) => e,
            Err(_) => continue,
        };
        if entry.file_type().is_some_and(|ft| ft.is_dir()) {
            continue;
        }
        // The pattern selects among the entries the walk lets through. Handed to
        // the walk as an override, it would outrank the ignore files and walk
        // every entry it matches.
        if selector.matched(entry.path(), false).is_ignore() {
            continue;
        }
        if matches.len() >= max_results {
            truncated = true;
            break 'walk;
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
        "truncated": truncated,
    }))
}

// region:    --- Support

/// The glob answer's payload: the matched paths, relative to the search root,
/// how many there are, and whether the cap stopped the walk before it ran out.
#[derive(Debug, serde::Deserialize)]
struct GlobPayload {
    matches: Vec<String>,
    total: usize,
    truncated: bool,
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
