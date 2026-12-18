//! The sessions both surfaces draw, and the records they fold.
//!
//! The fixture is the session a user reported running the binary: the boot banner,
//! one assistant turn with its reasoning rail and its reply, a tool call the gate
//! cards with its preview and then completes, a user prompt, and a second reasoning
//! rail. The further fixtures are the spacing the pair rule owes a banded card: two
//! gated calls back to back, and a bare call standing below a card with another bare
//! call under it.

use agnt_kernel::{
    InferenceId, InferenceRecord, PermissionRecord, PromptRecord, PromptStamps, RequestId,
    SessionId, SessionLifecycle, SessionRecord, ToolCall, ToolOutcome, ToolRecord, ToolSource,
    Usage,
};

use super::PROMPT;

/// The session both surfaces draw.
pub(super) fn fixture() -> Vec<SessionRecord> {
    let mut records = pending_moment();
    records.extend(tool_completion());
    records.push(prompt_record());
    records.extend(rail_two());
    records
}

/// The session whose first message is the user's: the boot banner, the prompt as
/// the list's head, then the reasoning rail it opened.
pub(super) fn first_message() -> Vec<SessionRecord> {
    let mut records = vec![session_started()];
    records.push(prompt_record());
    records.extend(rail_two());
    records
}

/// The session at the moment the gate's card stands on the pane: the boot banner,
/// the first turn, and the call the gate carded and dispatched — with no completion
/// yet.
pub(super) fn pending_moment() -> Vec<SessionRecord> {
    let mut records = vec![session_started()];
    records.extend(turn_one());
    records.extend(tool_pending());
    records
}

/// The session with two banded cards back to back: each call gated with its own
/// preview and then completed, and the second starting on the first's completion.
pub(super) fn two_cards() -> Vec<SessionRecord> {
    let mut records = vec![session_started()];
    records.extend(gated_edit("src/render.rs", EDIT_DIFF));
    records.extend(completed_edit("src/render.rs", EDIT_DIFF));
    records.extend(gated_edit("src/planner.rs", SECOND_DIFF));
    records.extend(completed_edit("src/planner.rs", SECOND_DIFF));
    records
}

/// The session with a bare call standing below a banded card, and a second bare
/// call under it: the pair the rule keeps flush.
pub(super) fn card_then_bare_calls() -> Vec<SessionRecord> {
    let mut records = vec![session_started()];
    records.extend(gated_edit("src/render.rs", EDIT_DIFF));
    records.extend(completed_edit("src/render.rs", EDIT_DIFF));
    records.extend(read_call("a.rs"));
    records.extend(read_completion("a.rs"));
    records.extend(read_call("b.rs"));
    records.extend(read_completion("b.rs"));
    records
}

/// The session boundary a fresh start publishes: the pane paints its boot chrome
/// from it, and the drawer folds no row of its own.
fn session_started() -> SessionRecord {
    SessionRecord::Session(SessionLifecycle::Started {
        session_id: SessionId::new("session-1"),
        hydrated: false,
    })
}

/// The call the gate cards before it runs: an `edit` whose proposed diff bands.
fn tool_pending() -> Vec<SessionRecord> {
    gated_edit("src/render.rs", EDIT_DIFF)
}

/// The card and the call it gates: one `edit` whose proposed diff carries `diff`,
/// carded by the gate.
fn gated_edit(path: &str, diff: &str) -> Vec<SessionRecord> {
    let call = edit_call(path);
    vec![
        SessionRecord::Tool(ToolRecord::Started { call: call.clone() }),
        SessionRecord::Permission(PermissionRecord::Requested {
            request_id: RequestId::mint(),
            call,
            rule_identity: "tool:edit".to_string(),
            scope: "global".to_string(),
            pattern: "*".to_string(),
            target_field: None,
            mode: None,
            summary: "{}".to_string(),
            shows_preview: true,
            preview: Some(diff.to_string()),
        }),
    ]
}

/// The card's completion: the diff the edit made, written in place.
fn tool_completion() -> Vec<SessionRecord> {
    completed_edit("src/render.rs", EDIT_DIFF)
}

/// The completion of the `edit` whose diff is `diff`: the body replaces the preview
/// in the entry's one display slot.
fn completed_edit(path: &str, diff: &str) -> Vec<SessionRecord> {
    vec![SessionRecord::Tool(ToolRecord::Completed {
        call: edit_call(path),
        outcome: ToolOutcome::Success {
            text: diff.to_string(),
        },
        elapsed_millis: Some(40),
    })]
}

/// The call the fixture cards and completes, for the path its arguments name. Its
/// id derives from the name and the arguments, so both records of one call name it,
/// and two paths name two calls.
fn edit_call(path: &str) -> ToolCall {
    ToolCall::new(
        "edit",
        ToolSource::Builtin,
        format!(r#"{{"path":"{path}"}}"#),
    )
}

/// A call that draws no card above its row: a `read` carries no preview, so the
/// call is its one row while it runs.
fn read_call(path: &str) -> Vec<SessionRecord> {
    vec![SessionRecord::Tool(ToolRecord::Started {
        call: read(path),
    })]
}

/// The bare call's completion: the call's kind draws no result body for a read, so
/// the entry keeps no display and stays the bare call.
fn read_completion(path: &str) -> Vec<SessionRecord> {
    vec![SessionRecord::Tool(ToolRecord::Completed {
        call: read(path),
        outcome: ToolOutcome::Success {
            text: "read 4 lines".to_string(),
        },
        elapsed_millis: Some(8),
    })]
}

/// The read call naming `path`.
fn read(path: &str) -> ToolCall {
    ToolCall::new(
        "read",
        ToolSource::Builtin,
        format!(r#"{{"path":"{path}"}}"#),
    )
}

/// The diff the edit proposed and made: one hunk, narrow enough for the fixture's
/// width.
const EDIT_DIFF: &str = "--- a/src/render.rs\n+++ b/src/render.rs\n@@ -1 +1 @@\n-old\n+new\n";

/// The second edit's diff: its own path, so its call is a call of its own.
const SECOND_DIFF: &str = "--- a/src/planner.rs\n+++ b/src/planner.rs\n@@ -1 +1 @@\n-old\n+new\n";

/// The prompt the user submits between the two rails: the record the loop hands
/// the drawer when it dispatches, and the one the pane folds from the bus.
fn prompt_record() -> SessionRecord {
    SessionRecord::Prompt(PromptRecord {
        text: PROMPT.to_string(),
        stamps: stamps(),
        task_id: None,
    })
}

/// The footer facts the prompt's row states.
///
/// The loop holds the identity pair and no stamp: an instant read on the surface
/// would move on every repaint of the queue, so the stamp stays the record's. The
/// fixture therefore folds the prompt with the facts the loop holds and no instant
/// of its own — the one segment a settled record adds is pinned by the per-surface
/// echo golden, never by this one.
fn stamps() -> PromptStamps {
    PromptStamps {
        millis: None,
        model: Some("openai/gpt-5".to_string()),
        agent: Some("default".to_string()),
    }
}

/// The first turn: a reasoning rail, then the reply.
fn turn_one() -> Vec<SessionRecord> {
    let inference = InferenceId::mint();
    vec![
        started(inference),
        reasoning_chunk(inference, "weighing the seams"),
        reasoning_settled(inference, "the seams settled"),
        chunk(inference, "the drawer plans one frame"),
        completed(),
    ]
}

/// The second turn's rail.
fn rail_two() -> Vec<SessionRecord> {
    let inference = InferenceId::mint();
    vec![
        started(inference),
        reasoning_chunk(inference, "reading the plan"),
        reasoning_settled(inference, "the plan is one walk"),
    ]
}

fn started(inference: InferenceId) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Started { inference })
}

fn reasoning_chunk(inference: InferenceId, aggregated: &str) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::ReasoningChunk {
        inference,
        delta: aggregated.to_string(),
        aggregated: aggregated.to_string(),
    })
}

fn reasoning_settled(inference: InferenceId, thinking: &str) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::ReasoningSettled {
        inference,
        thinking: Some(thinking.to_string()),
        redacted: false,
        elapsed_millis: Some(1_200),
    })
}

fn chunk(inference: InferenceId, aggregated: &str) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Chunk {
        inference,
        delta: aggregated.to_string(),
        aggregated: aggregated.to_string(),
    })
}

fn completed() -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Completed {
        usage: Usage {
            input_tokens: 12,
            output_tokens: 8,
            total_tokens: Some(20),
            reasoning_tokens: None,
            cost: None,
            cost_complete: false,
        },
    })
}
