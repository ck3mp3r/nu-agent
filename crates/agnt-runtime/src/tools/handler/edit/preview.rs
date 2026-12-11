//! The permission gate's pre-execution preview of an edit.

use std::path::Path;

use serde_json::Value as JsonValue;

use super::super::builtin_tool::Previewable;
use super::resolve::resolve_edit_operation;
use super::response::edit_preview_diff;
use super::tool::EditTool;
use super::types::{EditArgs, EditToolMode, ResolvedEditOperation, parse_edit_mode};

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

        let resolved_path = super::super::resolve_fs_path_for_cwd(&edit_args.path, cwd);
        let operation = resolve_edit_operation(&edit_args, &resolved_path).ok()?;
        let plan = match &operation {
            ResolvedEditOperation::SearchReplace(sr_op) => {
                crate::tools::fs::core::plan_search_replace_edit(&resolved_path, sr_op).ok()?
            }
            ResolvedEditOperation::Create { content } => {
                if !resolved_path.parent().is_some_and(|p| p.exists()) {
                    return None;
                }
                crate::tools::fs::core::plan_create_file(&resolved_path, content).ok()?
            }
            ResolvedEditOperation::Range { range, replacement } => {
                crate::tools::fs::core::plan_line_range_edit(
                    &resolved_path,
                    edit_args.expected_version.as_deref(),
                    *range,
                    replacement,
                )
                .ok()?
            }
        };

        if plan.noop || plan.conflict {
            return None;
        }

        Some(edit_preview_diff(&edit_args.path, &plan))
    }
}
