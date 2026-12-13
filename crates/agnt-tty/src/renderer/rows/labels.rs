//! The labels this surface prints: what a record's enum says in a terminal.
//!
//! A record carries the enum and the row carries the words, and the words are
//! this crate's to choose.

use agnt_kernel::{AutoResolution, CompactionSource};

/// The label this drawer prints for a compaction's source.
///
/// The mapping is the drawer's: the record carries the enum, and this crate owns
/// the byte-for-byte text a terminal shows.
pub(crate) fn compaction_source_text(source: CompactionSource) -> &'static str {
    match source {
        CompactionSource::Auto => "auto",
        CompactionSource::Manual => "slash",
    }
}

/// The label this drawer prints for a policy resolution.
pub(super) fn auto_resolution_text(action: AutoResolution) -> &'static str {
    match action {
        AutoResolution::Allow => "allow",
        AutoResolution::Deny => "deny",
    }
}

/// The row that opens a turn's block.
///
/// The attribution the spine carries is the task the turn runs for; a turn that
/// runs for no peer task names none, and the row invents no id for it. The prompt
/// is the record's content, not the boundary's: what follows the row is the
/// answer a reader came for.
pub(super) fn turn_open_row(task_id: Option<&str>) -> String {
    match task_id {
        Some(task_id) => format!("▶ turn started (task={task_id})"),
        None => "▶ turn started".to_string(),
    }
}

/// The label this drawer prints for a tool-error kind.
pub(super) fn tool_error_text(kind: agnt_kernel::ToolErrorKind) -> &'static str {
    match kind {
        agnt_kernel::ToolErrorKind::InvalidArgs => "invalid_args",
        agnt_kernel::ToolErrorKind::Timeout => "timeout",
        agnt_kernel::ToolErrorKind::Cancelled => "cancelled",
        agnt_kernel::ToolErrorKind::NotFound => "not_found",
        agnt_kernel::ToolErrorKind::PermissionDenied => "permission_denied",
        agnt_kernel::ToolErrorKind::RateLimited => "rate_limited",
        agnt_kernel::ToolErrorKind::Provider => "provider",
        agnt_kernel::ToolErrorKind::Network => "network",
        agnt_kernel::ToolErrorKind::Other => "other",
        agnt_kernel::ToolErrorKind::ToolResultError => "tool_result_error",
        agnt_kernel::ToolErrorKind::Denied => "denied",
    }
}

/// The head of a compaction summary, as a terminal row shows it.
pub(super) fn summary_preview(summary: &str) -> String {
    summary.chars().take(200).collect()
}

/// The label this renderer prints for a tool source.
pub(super) trait ToolSourceLabel {
    fn label(self) -> &'static str;
}

impl ToolSourceLabel for agnt_runtime::tools::handler::ToolSource {
    fn label(self) -> &'static str {
        match self {
            Self::Closure => "closure",
            Self::Mcp => "mcp",
            Self::Builtin => "builtin",
            Self::Unknown => "unknown",
        }
    }
}
