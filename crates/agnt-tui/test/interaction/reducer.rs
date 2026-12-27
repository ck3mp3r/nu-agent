//! Reducer tests for the system-event fold.
//! Domain-local effect assertions live in `state/{tool,llm,compaction,turn}_test.rs`;
//! the tests here cover orchestration-level behavior (phase, input lock,
//! abort, finalize boundaries) through `reduce`.
//!
//! The suite is split into topical sub-files. Shared imports, the `Result`
//! alias, and the helper re-exports live here; each sub-file pulls them in
//! with `use super::*;`.

// region:    --- Modules

#[path = "reducer/a2a_task.rs"]
mod a2a_task;

#[path = "reducer/cancel.rs"]
mod cancel;

#[path = "reducer/cancel_sequence.rs"]
mod cancel_sequence;

#[path = "reducer/event_matrix.rs"]
mod event_matrix;

#[path = "reducer/input_matrix.rs"]
mod input_matrix;

#[path = "reducer/mode.rs"]
mod mode;

#[path = "reducer/notice.rs"]
mod notice;

#[path = "reducer/phase.rs"]
mod phase;

#[path = "reducer/scroll.rs"]
mod scroll;

#[path = "reducer/session_switch.rs"]
mod session_switch;

#[path = "reducer/spine_release.rs"]
mod spine_release;

#[path = "reducer/support.rs"]
mod support;

#[path = "reducer/user_action.rs"]
mod user_action;

#[path = "reducer/visual.rs"]
mod visual;

use support::*;

// endregion: --- Modules

use crate::interaction::input::{Key, UiInput};
use crate::test_support::{
    entry_text, fold_turn_completed, inference_chunk, inference_completed, inference_started,
    system_message, tool_completed, tool_started, turn_completed,
};
use crate::{
    interaction::reducer::{
        ESC_ABORT_CONFIRM_STATUS, ESC_CANCEL_PENDING_STATUS, RenderInput,
        VISUAL_REQUIRES_TRANSCRIPT_FOCUS_STATUS,
    },
    state::{AppState, InputMode, InputState, PaneFocus, PromptStatus, ScrollState, UiPhase},
};
use agnt_render::transcript::entry::{MessageEntry, TranscriptEntry};
use agnt_render::transcript::ir::MessageRole;
use agnt_runtime::protocol::events::{PermissionRecord, SessionRecord};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;
