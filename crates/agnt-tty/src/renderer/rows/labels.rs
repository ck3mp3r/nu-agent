//! The labels this surface prints: what a record's enum says in a terminal.
//!
//! A record carries the enum and the row carries the words, and the words are
//! this crate's to choose.

use agnt_kernel::{AutoResolution, CompactionSource, ToolErrorKind};

use crate::view::TtyView;

// region:    --- Labels

/// The label this drawer prints for a compaction's source. The mapping is the
/// drawer's: the record carries the enum, and this crate owns the byte-for-byte
/// text a terminal shows.
impl TtyView for CompactionSource {
    fn label(&self) -> &'static str {
        match self {
            CompactionSource::Auto => "auto",
            CompactionSource::Manual => "slash",
        }
    }
}

/// The label this drawer prints for a policy resolution.
impl TtyView for AutoResolution {
    fn label(&self) -> &'static str {
        match self {
            AutoResolution::Allow => "allow",
            AutoResolution::Deny => "deny",
        }
    }
}

/// The label this drawer prints for a tool-error kind.
impl TtyView for ToolErrorKind {
    fn label(&self) -> &'static str {
        match self {
            ToolErrorKind::InvalidArgs => "invalid_args",
            ToolErrorKind::Timeout => "timeout",
            ToolErrorKind::Cancelled => "cancelled",
            ToolErrorKind::NotFound => "not_found",
            ToolErrorKind::PermissionDenied => "permission_denied",
            ToolErrorKind::RateLimited => "rate_limited",
            ToolErrorKind::Provider => "provider",
            ToolErrorKind::Network => "network",
            ToolErrorKind::Other => "other",
            ToolErrorKind::ToolResultError => "tool_result_error",
            ToolErrorKind::Denied => "denied",
        }
    }
}

/// The label this renderer prints for a tool source.
impl TtyView for agnt_runtime::tools::handler::ToolSource {
    fn label(&self) -> &'static str {
        match self {
            Self::Closure => "closure",
            Self::Mcp => "mcp",
            Self::Builtin => "builtin",
            Self::Unknown => "unknown",
        }
    }
}

// endregion: --- Labels

// region:    --- Rows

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

/// The head of a compaction summary, as a terminal row shows it.
pub(super) fn summary_preview(summary: &str) -> String {
    summary.chars().take(200).collect()
}

// endregion: --- Rows
