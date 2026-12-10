use serde_json::Value as JsonValue;
use std::path::Path;

use super::{ErrorRecord, ToolErrorKind, builtin_tool::BuiltinTool};
use crate::types::{ToolOutput, ToolResultContent};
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

    /// The call's face is the hit's name, source, and path, a blank line, then
    /// the skill's content; a miss answers one not-found line.
    ///
    /// The payload is read by parsing it, never by searching its text. Any shape
    /// the handler never produces falls back to the blocks' own face.
    fn model_face(content: &[ToolResultContent]) -> String {
        match skill_shape(content) {
            Some(SkillShape::Found {
                name,
                source,
                path,
                content: body,
            }) => format!("{name} ({source}): {path}\n\n{body}"),
            Some(SkillShape::Miss { name }) => format!("skill not found: {name}"),
            None => crate::tools::limits::blocks_face(content).unwrap_or_default(),
        }
    }
}

// region:    --- Support

/// The skill answer's payload, as either shape the handler answers: a hit
/// carries where the skill came from and what it holds; a miss carries the name
/// that found nothing.
#[derive(Debug, serde::Deserialize)]
struct SkillPayload {
    name: String,
    #[serde(default)]
    found: Option<bool>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    content: Option<String>,
}

/// The two shapes the handler answers with.
enum SkillShape {
    Found {
        name: String,
        source: String,
        path: String,
        content: String,
    },
    Miss {
        name: String,
    },
}

/// Parse the one JSON block into one of the handler's two answer shapes; any
/// other shape — including a `found` flag the handler never sets — is `None`.
fn skill_shape(content: &[ToolResultContent]) -> Option<SkillShape> {
    let [ToolResultContent::Json { value }] = content else {
        return None;
    };
    let payload: SkillPayload = serde_json::from_value(value.clone()).ok()?;
    let body = (payload.source, payload.path, payload.content);
    match (payload.found, body) {
        (None, (Some(source), Some(path), Some(content))) => Some(SkillShape::Found {
            name: payload.name,
            source,
            path,
            content,
        }),
        (Some(false), (None, None, None)) => Some(SkillShape::Miss { name: payload.name }),
        _ => None,
    }
}

// endregion: --- Support

#[cfg(test)]
#[path = "../../../test/tools/handler/skill.rs"]
mod tests;
