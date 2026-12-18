//! Hydration replay: the replay lane and its determinism contract.
//!
//! The determinism test is the hydration contract: the state a replay produces
//! equals the state the same event log produces when the reducer folds it live.
//!
//! Split by topic: `replay.rs` holds the replay lane and its determinism
//! contract. The fixtures stay here, where `super::*` reaches them.
use super::*;

use crate::interaction::cancel::CancelController;
use crate::interaction::reducer::RenderInput;
use crate::test_support::entry_text;
use agnt_render::transcript::entry::{MessageEntry, TranscriptEntry};
use agnt_render::transcript::ir::{Display, MessageRole};
use agnt_render::transcript::renderer::ItemStatus;
use agnt_runtime::protocol::events::{SessionRecord, ToolOutcome, ToolRecord};

use crate::test_support::{
    reload_log, reloaded_assistant, reloaded_assistant_totals, reloaded_compaction,
    reloaded_prompt, reloaded_prompt_stamped, reloaded_tool, reloaded_turn_end,
};

pub(super) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// One display flattened to the text a backend draws, line by line.
fn display_text(display: &Display) -> String {
    display
        .project_lines()
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.text.as_str())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

// region:    --- Fixtures

/// A gate record for the call `name`/`arguments`, carrying `preview` as the
/// card's content — the shape the replay boundary hands the fold.
fn gate(name: &str, arguments: &str, preview: Option<&str>) -> agnt_kernel::PermissionRecord {
    agnt_kernel::PermissionRecord::Requested {
        request_id: agnt_kernel::RequestId::from_minted("perm-0000000000000001"),
        call: agnt_kernel::ToolCall::new(name, agnt_kernel::ToolSource::Builtin, arguments),
        rule_identity: format!("tool:{name}"),
        scope: "tool".to_string(),
        pattern: name.to_string(),
        target_field: None,
        mode: None,
        summary: "{}".to_string(),
        shows_preview: true,
        preview: preview.map(str::to_string),
    }
}

/// The log one gated call replays as: its start, the gate narration between the
/// pair, and its completion, closed by the turn boundary.
fn gated_pair(
    name: &str,
    arguments: &str,
    result: &str,
    gate: agnt_kernel::PermissionRecord,
) -> Vec<SessionRecord> {
    let mut records = reloaded_tool(
        name,
        arguments,
        ToolOutcome::Success {
            text: result.to_string(),
        },
    );
    records.insert(1, SessionRecord::Permission(gate));
    records.extend(reloaded_turn_end());
    records
}

/// The `edit` result text an `edit` call leaves in the transcript: the path it
/// changed and the diff it made, as the handler returned them.
fn edit_result(path: &str, diff: &str) -> String {
    // `serde_json` is not a test dependency here: build the handler's own shape.
    let escaped = diff
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n");
    format!("{{\"path\":\"{path}\",\"diff\":\"{escaped}\"}}")
}

/// A two-turn persisted session: prose, a finished tool call with its result, a
/// compaction summary, and prose after it.
fn persisted_session() -> Vec<SessionRecord> {
    let diff = "--- a\n+++ b\n";
    reload_log([
        reloaded_prompt("first question"),
        reloaded_assistant_totals("first answer", 3, 2, 5),
        reloaded_tool(
            "edit",
            r#"{"path":"a.rs"}"#,
            ToolOutcome::Success {
                text: edit_result("a.rs", diff),
            },
        ),
        reloaded_turn_end(),
        reloaded_prompt("second question"),
        reloaded_compaction("## Summary\n- alpha"),
        reloaded_assistant("third answer"),
        reloaded_turn_end(),
    ])
}

/// Fold the log the way the live session folds it: one reduce per record, the
/// effect queue drained after each, exactly as the coordinator does.
fn live_reduction(records: &[SessionRecord]) -> AppState {
    let cancel_controller = CancelController::default();
    let mut state = AppState::default();
    for record in records {
        state.reduce(RenderInput::Record(record), None);
        state.discard_pending_events(&cancel_controller);
        while state.take_next_launch_request().is_some() {}
    }
    state
}

/// The displayed token counters, in the order the status line reads them.
fn token_state(state: &AppState) -> (Option<u64>, Option<u64>, Option<u64>) {
    let tokens = &state.status.tokens;
    (
        tokens.latest_input_tokens,
        tokens.latest_output_tokens,
        tokens.latest_total_tokens,
    )
}

fn entry_roles(state: &AppState) -> Vec<&'static str> {
    state
        .transcript
        .entries()
        .iter()
        .map(|entry| match entry {
            TranscriptEntry::Message(message) if message.role == MessageRole::User => "user",
            TranscriptEntry::Message(_) => "assistant",
            TranscriptEntry::Tool(_) => "tool",
            TranscriptEntry::Task(_) => "task",
            TranscriptEntry::Reasoning(_) => "reasoning",
            TranscriptEntry::Notice(_) => "notice",
            TranscriptEntry::Banner(_) => "banner",
        })
        .collect()
}

/// Every user message row in the transcript, in order.
fn user_rows(state: &AppState) -> Vec<&MessageEntry> {
    state
        .transcript
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            TranscriptEntry::Message(message) if message.role == MessageRole::User => Some(message),
            _ => None,
        })
        .collect()
}

// endregion: --- Fixtures

// region:    --- Modules

mod parity;
mod replay;

// endregion: --- Modules
