use std::path::Path;

use serde_json::Value as JsonValue;

use super::{
    ErrorRecord, ToolErrorKind,
    builtin_tool::{BuiltinTool, Previewable},
};
use crate::tools::fs::core::apply_search_replace_edit;
use crate::types::{ToolOutput, ToolResultContent};
use agnt_kernel::bus::CancelTx;

#[derive(Debug, serde::Deserialize)]
pub(super) struct EditArgs {
    pub(super) path: String,
    #[serde(default)]
    pub(super) expected_version: Option<String>,
    #[serde(default)]
    pub(super) mode: Option<String>,
    pub(super) operation: EditOperationArgs,
}

#[derive(Debug, serde::Deserialize, Clone)]
pub(super) struct EditOperationArgs {
    #[serde(default)]
    #[serde(rename = "type")]
    operation_type: Option<String>,
    #[serde(default)]
    search: Option<String>,
    #[serde(default)]
    replacement: Option<String>,
    #[serde(default)]
    match_mode: Option<String>,
    #[serde(default)]
    occurrence: Option<String>,
    #[serde(default)]
    content: Option<String>,
}

#[derive(Debug, Clone)]
pub(super) enum ResolvedEditOperation {
    SearchReplace(crate::tools::fs::core::EditOperation),
    Create { content: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditToolMode {
    Preview,
    Apply,
}

impl EditToolMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Preview => "preview",
            Self::Apply => "apply",
        }
    }
}

fn parse_edit_match_mode(
    value: Option<&str>,
) -> Result<crate::tools::fs::core::EditMatchMode, ErrorRecord> {
    match value.unwrap_or("literal") {
        "literal" => Ok(crate::tools::fs::core::EditMatchMode::Literal),
        "regex" => Ok(crate::tools::fs::core::EditMatchMode::Regex),
        other => Err(ErrorRecord::new(
            ToolErrorKind::InvalidArgs,
            format!("Invalid edit.match_mode '{other}': expected 'literal' or 'regex'"),
        )),
    }
}

fn parse_edit_occurrence(
    value: Option<&str>,
) -> Result<crate::tools::fs::core::EditOccurrence, ErrorRecord> {
    match value.unwrap_or("first") {
        "first" => Ok(crate::tools::fs::core::EditOccurrence::First),
        "all" => Ok(crate::tools::fs::core::EditOccurrence::All),
        other => Err(ErrorRecord::new(
            ToolErrorKind::InvalidArgs,
            format!("Invalid edit.occurrence '{other}': expected 'first' or 'all'"),
        )),
    }
}

pub fn parse_edit_mode(value: Option<&str>) -> Result<EditToolMode, ErrorRecord> {
    match value.unwrap_or("apply") {
        "preview" => Ok(EditToolMode::Preview),
        "apply" => Ok(EditToolMode::Apply),
        other => Err(ErrorRecord::new(
            ToolErrorKind::InvalidArgs,
            format!("Invalid edit.mode '{other}': expected 'preview' or 'apply'"),
        )),
    }
}

fn make_edit_diagnostic(class: &str, message: impl Into<String>) -> JsonValue {
    serde_json::json!({
        "class": class,
        "message": message.into(),
    })
}

// region:    --- Support

// endregion: --- Support

/// Attach the proposed diff to the tool result as data, under the `diff` key a
/// surface reads to draw the change. Nothing here is drawn.
fn embed_diff(response: &mut JsonValue, diff: &str) {
    if let Some(obj) = response.as_object_mut() {
        obj.insert("diff".to_string(), JsonValue::String(diff.to_string()));
    }
}

/// The proposed unified diff of an edit plan, as text. The permission gate
/// carries it as data; how a diff is drawn belongs to the surface.
pub(super) fn edit_preview_diff(path: &str, plan: &crate::tools::fs::core::EditPlan) -> String {
    crate::tools::fs::diff::compute_edit_unified_diff(
        std::path::Path::new(path),
        &plan.previous_content,
        &plan.new_content,
    )
    .text
}

pub(super) fn resolve_edit_operation(
    args: &EditArgs,
) -> Result<ResolvedEditOperation, ErrorRecord> {
    let operation = &args.operation;
    let op_type = operation
        .operation_type
        .as_deref()
        .unwrap_or("search_replace");

    match op_type {
        "create" => {
            let content = operation.content.clone().ok_or(ErrorRecord::new(
                ToolErrorKind::InvalidArgs,
                "Invalid edit arguments: missing field `operation.content` for create operation",
            ))?;
            Ok(ResolvedEditOperation::Create { content })
        }
        "search_replace" => {
            let search = operation.search.clone().ok_or(ErrorRecord::new(
                ToolErrorKind::InvalidArgs,
                "Invalid edit arguments: missing field `operation.search` for search_replace operation",
            ))?;
            let replacement = operation.replacement.clone().ok_or(ErrorRecord::new(
                ToolErrorKind::InvalidArgs,
                "Invalid edit arguments: missing field `operation.replacement` for search_replace operation",
            ))?;
            let match_mode = parse_edit_match_mode(operation.match_mode.as_deref())?;
            let occurrence = parse_edit_occurrence(operation.occurrence.as_deref())?;
            Ok(ResolvedEditOperation::SearchReplace(
                crate::tools::fs::core::EditOperation {
                    search,
                    replacement,
                    match_mode,
                    occurrence,
                },
            ))
        }
        other => Err(ErrorRecord::new(
            ToolErrorKind::InvalidArgs,
            format!("Invalid edit.operation.type '{other}': expected 'search_replace' or 'create'"),
        )),
    }
}

fn build_edit_contract_response(
    path: &str,
    mode: EditToolMode,
    plan: crate::tools::fs::core::EditPlan,
    applied: bool,
    summary: Option<&crate::tools::fs::core::EditSummary>,
) -> JsonValue {
    let diff = crate::tools::fs::diff::compute_edit_unified_diff(
        std::path::Path::new(path),
        &plan.previous_content,
        &plan.new_content,
    );

    let (wrote, changed, noop, conflict, expected_version, previous_version, new_version) =
        match summary {
            Some(s) => (
                s.wrote,
                s.changed,
                s.noop,
                s.conflict,
                s.expected_version.clone(),
                s.previous_version.clone(),
                s.new_version.clone(),
            ),
            None => (
                applied && plan.would_change,
                plan.would_change,
                plan.noop,
                plan.conflict,
                plan.expected_version,
                plan.previous_version,
                plan.new_version,
            ),
        };

    let mut diagnostics = Vec::new();
    if conflict {
        diagnostics.push(make_edit_diagnostic(
            "stale",
            format!(
                "stale expected_version '{}' (current '{}')",
                expected_version, previous_version
            ),
        ));
    }

    serde_json::json!({
        "path": path,
        "mode": mode.as_str(),
        "proposal_id": serde_json::Value::Null,
        "applied": applied,
        "would_change": changed,
        "diff": diff.text,
        "stats": {
            "replacements": plan.replacements,
            "previous_bytes": plan.previous_bytes,
            "new_bytes": plan.new_bytes,
            "previous_lines": plan.previous_lines,
            "new_lines": plan.new_lines,
            "files_changed": diff.stats.files_changed,
            "insertions": diff.stats.insertions,
            "deletions": diff.stats.deletions,
            "diff_truncated": diff.truncated,
            "omitted_files": diff.omitted_files,
            "omitted_hunks": diff.omitted_hunks
        },
        "diagnostics": diagnostics,
        "changed": changed,
        "replacements": plan.replacements,
        "wrote": wrote,
        "noop": noop,
        "conflict": conflict,
        "expected_version": expected_version,
        "previous_version": previous_version,
        "new_version": new_version,
    })
}

/// Build the handler error for a search_replace plan that cannot be applied:
/// a version conflict or a no-op (search string not found, or replacement
/// identical to the search string). The message names the reason and the path,
/// and is the whole face the model reads: the record carries no payload.
fn noop_or_conflict_error(path: &str, plan: crate::tools::fs::core::EditPlan) -> ErrorRecord {
    let message = if plan.conflict {
        format!(
            "edit conflict: '{path}' was modified since it was read (expected version '{}', current '{}')",
            plan.expected_version, plan.previous_version
        )
    } else if plan.replacements == 0 {
        format!("edit no change: search string not found in '{path}'")
    } else {
        format!("edit no change: replacement is identical to the search string in '{path}'")
    };

    ErrorRecord::new(ToolErrorKind::InvalidArgs, message)
}

/// Build the handler error for a create plan whose target file already exists.
fn create_conflict_error(path: &str) -> ErrorRecord {
    ErrorRecord::new(
        ToolErrorKind::InvalidArgs,
        format!("edit conflict: file already exists: '{path}'"),
    )
}

/// The handler error a filesystem mutation failure becomes: the record kind,
/// and the error's own Display as the sentence. No payload rides along — the
/// sentence is the whole face the model reads.
pub(crate) fn map_mutate_error(error: crate::tools::fs::core::MutateError) -> ErrorRecord {
    use crate::tools::fs::core::MutateError;

    let kind = match &error {
        MutateError::Io(_) => ToolErrorKind::Other,
        MutateError::MissingExpectedVersion
        | MutateError::Conflict(_)
        | MutateError::InvalidRegexPattern { .. } => ToolErrorKind::InvalidArgs,
    };
    ErrorRecord::new(kind, error.to_string())
}

pub struct EditTool;

/// The edit answer's face payload: the unified diff the call made.
#[derive(Debug, serde::Deserialize)]
struct EditFace {
    diff: String,
}

/// Parse the one JSON block into the handler's answer shape; any other shape is
/// `None`.
fn edit_shape(content: &[ToolResultContent]) -> Option<EditFace> {
    let [ToolResultContent::Json { value }] = content else {
        return None;
    };
    serde_json::from_value(value.clone()).ok()
}

impl BuiltinTool for EditTool {
    const NAME: &'static str = "edit";

    async fn execute(
        args: &JsonValue,
        cwd: &Path,
        _cancel: &CancelTx,
    ) -> Result<ToolOutput, ErrorRecord> {
        let edit_args: EditArgs = serde_json::from_value(args.clone()).map_err(|e| {
            ErrorRecord::new(
                ToolErrorKind::InvalidArgs,
                format!("Invalid edit arguments: {e}"),
            )
        })?;

        let resolved_path = super::resolve_fs_path_for_cwd(&edit_args.path, cwd);
        let mode = parse_edit_mode(edit_args.mode.as_deref())?;
        let operation = resolve_edit_operation(&edit_args)?;

        match operation {
            ResolvedEditOperation::SearchReplace(sr_op) => {
                let plan = match crate::tools::fs::core::plan_search_replace_edit(
                    &resolved_path,
                    edit_args.expected_version.as_deref(),
                    &sr_op,
                ) {
                    Ok(plan) => plan,
                    Err(err) => return Err(map_mutate_error(err)),
                };

                match mode {
                    EditToolMode::Preview => {
                        Ok(
                            build_edit_contract_response(&edit_args.path, mode, plan, false, None)
                                .into(),
                        )
                    }
                    EditToolMode::Apply => {
                        if plan.conflict || !plan.would_change {
                            return Err(noop_or_conflict_error(&edit_args.path, plan));
                        }

                        let preview_diff = edit_preview_diff(&edit_args.path, &plan);

                        let summary = match apply_search_replace_edit(
                            &resolved_path,
                            edit_args.expected_version.as_deref(),
                            &sr_op,
                        ) {
                            Ok(summary) => summary,
                            Err(crate::tools::fs::core::MutateError::Conflict(_)) => {
                                let refreshed_plan =
                                    match crate::tools::fs::core::plan_search_replace_edit(
                                        &resolved_path,
                                        edit_args.expected_version.as_deref(),
                                        &sr_op,
                                    ) {
                                        Ok(refreshed_plan) => refreshed_plan,
                                        Err(err) => return Err(map_mutate_error(err)),
                                    };
                                return Err(noop_or_conflict_error(
                                    &edit_args.path,
                                    refreshed_plan,
                                ));
                            }
                            Err(err) => return Err(map_mutate_error(err)),
                        };

                        if summary.conflict {
                            let refreshed_plan =
                                match crate::tools::fs::core::plan_search_replace_edit(
                                    &resolved_path,
                                    edit_args.expected_version.as_deref(),
                                    &sr_op,
                                ) {
                                    Ok(refreshed_plan) => refreshed_plan,
                                    Err(err) => return Err(map_mutate_error(err)),
                                };
                            return Err(noop_or_conflict_error(&edit_args.path, refreshed_plan));
                        }

                        let mut response = build_edit_contract_response(
                            &edit_args.path,
                            mode,
                            plan,
                            true,
                            Some(&summary),
                        );
                        embed_diff(&mut response, &preview_diff);
                        Ok(response.into())
                    }
                }
            }
            ResolvedEditOperation::Create { content } => {
                if resolved_path.parent().is_some_and(|p| !p.exists()) {
                    return Err(ErrorRecord::new(
                        ToolErrorKind::Other,
                        format!("Parent directory does not exist for '{}'", edit_args.path),
                    ));
                }

                let plan = match crate::tools::fs::core::plan_create_file(&resolved_path, &content)
                {
                    Ok(plan) => plan,
                    Err(err) => return Err(map_mutate_error(err)),
                };

                match mode {
                    EditToolMode::Preview => {
                        Ok(
                            build_edit_contract_response(&edit_args.path, mode, plan, false, None)
                                .into(),
                        )
                    }
                    EditToolMode::Apply => {
                        if plan.conflict {
                            return Err(create_conflict_error(&edit_args.path));
                        }

                        let preview_diff = edit_preview_diff(&edit_args.path, &plan);

                        let summary = match crate::tools::fs::core::apply_create_file(
                            &resolved_path,
                            &content,
                        ) {
                            Ok(summary) => summary,
                            Err(err) => return Err(map_mutate_error(err)),
                        };

                        if summary.conflict {
                            return Err(create_conflict_error(&edit_args.path));
                        }

                        let mut response = build_edit_contract_response(
                            &edit_args.path,
                            mode,
                            plan,
                            true,
                            Some(&summary),
                        );
                        embed_diff(&mut response, &preview_diff);
                        Ok(response.into())
                    }
                }
            }
        }
    }

    /// The call's face is the unified diff it made, and nothing else: the answer
    /// carries no second content face.
    ///
    /// The payload is read by parsing it, never by searching its text. Any shape
    /// the handler never produces falls back to the blocks' own face.
    fn model_face(content: &[ToolResultContent]) -> String {
        let Some(face) = edit_shape(content) else {
            return crate::tools::limits::blocks_face(content).unwrap_or_default();
        };
        face.diff
    }
}

impl Previewable for EditTool {
    /// Pre-execution diff preview for the permission gate. Parses the edit
    /// arguments, resolves the operation, plans the change against the file
    /// on disk, and renders the unified diff. Returns `None` for arguments
    /// that do not form a valid apply-mode operation, and for plans that
    /// would not change the file (no-op or version conflict) — there is no
    /// diff to approve, so the gate prompts bare.
    fn preview(args: &JsonValue, cwd: &Path) -> Option<String> {
        let edit_args: EditArgs = serde_json::from_value(args.clone()).ok()?;
        let mode = parse_edit_mode(edit_args.mode.as_deref()).ok()?;
        if mode != EditToolMode::Apply {
            return None;
        }

        let operation = resolve_edit_operation(&edit_args).ok()?;
        let resolved_path = super::resolve_fs_path_for_cwd(&edit_args.path, cwd);
        let plan = match &operation {
            ResolvedEditOperation::SearchReplace(sr_op) => {
                let preview_version = match edit_args.expected_version.as_deref() {
                    Some(version) => Some(version.to_string()),
                    None => std::fs::read_to_string(&resolved_path)
                        .ok()
                        .map(|content| crate::tools::fs::core::version_token(&content)),
                };
                crate::tools::fs::core::plan_search_replace_edit(
                    &resolved_path,
                    preview_version.as_deref(),
                    sr_op,
                )
                .ok()?
            }
            ResolvedEditOperation::Create { content } => {
                if !resolved_path.parent().is_some_and(|p| p.exists()) {
                    return None;
                }
                crate::tools::fs::core::plan_create_file(&resolved_path, content).ok()?
            }
        };

        if plan.noop || plan.conflict {
            return None;
        }

        Some(edit_preview_diff(&edit_args.path, &plan))
    }
}

#[cfg(test)]
#[path = "../../../test/tools/handler/edit.rs"]
mod tests;
