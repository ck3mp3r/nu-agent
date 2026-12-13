//! Stderr renderer contract tests: what each output mode, spinner state and
//! tool lifecycle writes, and what quiet mode suppresses.
//!
//! Split by topic: `modes.rs` holds the output modes and verbosity, `spinner.rs`
//! the spinner's gating and frames, `tool_lifecycle.rs` the tool completion
//! line, and `permission.rs` the permission cancellation line.

use super::super::StderrUiRenderer;
use super::{draw, mocha_theme, narrate, tool_call};
use crate::renderer::UiRenderer;
use agnt_kernel::bus::NarrationEvent;
use agnt_kernel::{
    InferenceId, InferenceRecord, NoticeKind, PermissionRecord, RequestId, SessionRecord, ToolCall,
    ToolOutcome, ToolRecord, ToolSource, TurnRecord, Usage,
};

use crate::policy::{ContentTier, UiPolicy, Verbosity};

/// The tier a bodies gate names: a surface that draws the bodies sits at the last
/// rung, and one that withholds them still carries the calls above the signals.
fn tier_of(bodies: bool) -> ContentTier {
    if bodies {
        ContentTier::Bodies
    } else {
        ContentTier::Calls
    }
}

#[path = "permission_auto_resolved.rs"]
mod permission_auto_resolved;

// region:    --- Modules

mod boundaries;
mod conversation;
mod modes;
mod permission;
mod permission_requested;
mod ready;
mod spinner;
mod tool_bodies;
mod tool_display;
mod tool_lifecycle;
mod tool_preview;

// endregion: --- Modules
