//! The `edit` tool: its call and the face the model reads.

use std::path::Path;

use serde_json::Value as JsonValue;

use super::super::{ErrorRecord, ToolErrorKind, builtin_tool::BuiltinTool};
use super::errors::{create_conflict_error, map_mutate_error};
use super::misses::search_miss_error;
use super::resolve::resolve_edit_operation;
use super::response::{build_edit_contract_response, edit_preview_diff, embed_diff};
use super::types::{EditArgs, EditToolMode, ResolvedEditOperation, parse_edit_mode};
use crate::tools::fs::core::apply_search_replace_edit;
use crate::types::{ToolOutput, ToolResultContent};
use agnt_kernel::bus::CancelTx;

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

        let resolved_path = super::super::resolve_fs_path_for_cwd(&edit_args.path, cwd);
        let mode = parse_edit_mode(edit_args.mode.as_deref())?;
        let operation = resolve_edit_operation(&edit_args, &resolved_path)?;

        match operation {
            ResolvedEditOperation::SearchReplace(sr_op) => {
                let plan = match crate::tools::fs::core::plan_search_replace_edit(
                    &resolved_path,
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
                        if !plan.would_change {
                            return Err(search_miss_error(
                                &edit_args.path,
                                &sr_op,
                                &plan.previous_content,
                            ));
                        }

                        let preview_diff = edit_preview_diff(&edit_args.path, &plan);

                        let summary = match apply_search_replace_edit(&resolved_path, &sr_op) {
                            Ok(summary) => summary,
                            Err(err) => return Err(map_mutate_error(err)),
                        };

                        if !summary.changed {
                            let refreshed = match crate::tools::fs::core::plan_search_replace_edit(
                                &resolved_path,
                                &sr_op,
                            ) {
                                Ok(refreshed) => refreshed,
                                Err(err) => return Err(map_mutate_error(err)),
                            };
                            return Err(search_miss_error(
                                &edit_args.path,
                                &sr_op,
                                &refreshed.previous_content,
                            ));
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
            ResolvedEditOperation::Range { range, replacement } => {
                let plan = match crate::tools::fs::core::plan_line_range_edit(
                    &resolved_path,
                    edit_args.expected_version.as_deref(),
                    range,
                    &replacement,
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
                        let preview_diff = edit_preview_diff(&edit_args.path, &plan);

                        let summary = match crate::tools::fs::core::apply_line_range_edit(
                            &resolved_path,
                            range,
                            &plan,
                        ) {
                            Ok(summary) => summary,
                            Err(err) => return Err(map_mutate_error(err)),
                        };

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
