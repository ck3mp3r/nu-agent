//! The edit answer: the unified diff, the stats, and the fixed shape a surface
//! reads as data.
//!
//! The envelope keeps a `diagnostics` array and always answers it empty: a refused
//! edit is a plain-text error, and a plan that found its target already there says so
//! with the `conflict` flag.

use serde_json::Value as JsonValue;

use super::types::EditToolMode;
use crate::tools::fs::core::{EditPlan, EditSummary};

/// Attach the proposed diff to the tool result as data, under the `diff` key a
/// surface reads to draw the change. Nothing here is drawn.
pub(super) fn embed_diff(response: &mut JsonValue, diff: &str) {
    if let Some(obj) = response.as_object_mut() {
        obj.insert("diff".to_string(), JsonValue::String(diff.to_string()));
    }
}

/// The proposed unified diff of an edit plan, as text. The permission gate
/// carries it as data; how a diff is drawn belongs to the surface.
pub(super) fn edit_preview_diff(path: &str, plan: &EditPlan) -> String {
    crate::tools::fs::diff::compute_edit_unified_diff(
        std::path::Path::new(path),
        &plan.previous_content,
        &plan.new_content,
    )
    .text
}

pub(super) fn build_edit_contract_response(
    path: &str,
    mode: EditToolMode,
    plan: EditPlan,
    applied: bool,
    summary: Option<&EditSummary>,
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
        "diagnostics": [],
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
