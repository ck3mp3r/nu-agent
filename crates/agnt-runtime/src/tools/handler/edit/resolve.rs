//! Resolving the `operation` object into the operation the tool runs.

use std::path::Path;

use super::super::{ErrorRecord, ToolErrorKind};
use super::types::{
    EditArgs, ResolvedEditOperation, parse_edit_match_mode, parse_edit_occurrence, parse_line_range,
};

pub(super) fn resolve_edit_operation(
    args: &EditArgs,
    path: &Path,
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
            if args.expected_version.is_some() {
                return Err(ErrorRecord::new(
                    ToolErrorKind::InvalidArgs,
                    "expected_version applies only to operation.type = 'range'",
                ));
            }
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
        "range" => {
            let range_text = operation.range.clone().ok_or(ErrorRecord::new(
                ToolErrorKind::InvalidArgs,
                "Invalid edit arguments: missing field `operation.range` for range operation",
            ))?;
            let replacement = operation.replacement.clone().ok_or(ErrorRecord::new(
                ToolErrorKind::InvalidArgs,
                "Invalid edit arguments: missing field `operation.replacement` for range operation",
            ))?;
            let range = parse_line_range(&range_text, path)?;
            Ok(ResolvedEditOperation::Range { range, replacement })
        }
        other => Err(ErrorRecord::new(
            ToolErrorKind::InvalidArgs,
            format!(
                "Invalid edit.operation.type '{other}': expected 'search_replace', 'create' or 'range'"
            ),
        )),
    }
}
