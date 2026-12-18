//! The re-hydration parity golden: one turn's facts, two arrivals, the same
//! bytes.
//!
//! A live turn streams: the call is dispatched, its card arrives on the gate lane,
//! the reasoning settles, the answer lands one delta at a time. A re-hydrated
//! session replays what the store kept: the prompt with its stamps, the same call
//! and its result, the settled reasoning, the whole answer in one chunk, and no
//! gate beat at all — the card is replanned from the call's own arguments at the
//! same door the gate runs.
//!
//! The contract this pins is source-independent: the same record folds into the
//! same entry type, the entry draws itself through its own `TtyView` impl, and the
//! frame is therefore the same bytes. A fact the replay loses — a stamp, a card —
//! is the store's round-trip to answer for, never something a surface may patch.

use agnt_kernel::{
    InferenceId, InferenceRecord, NoticeKind, NoticeRecord, PermissionRecord, PromptRecord,
    PromptStamps, RequestId, SessionId, SessionLifecycle, SessionRecord, ToolCall, ToolOutcome,
    ToolRecord, ToolSource, TurnRecord, Usage,
};
use agnt_render::Theme;
use agnt_render::transcript::entry::TranscriptEntry;

use crate::policy::{ContentTier, UiPolicy, Verbosity};
use crate::renderer::{RenderInput, UiRenderer};
use crate::transcript_view::{TranscriptFold, TranscriptView};

// region:    --- Types

/// The width both arrivals paint at.
const WIDTH: usize = 60;

/// The stamp the turn recorded (2025-12-04T22:13:20Z).
const STAMP: i64 = 1_765_000_000_000;

// endregion:    --- Types

// ===========================================================================
// One record set, two arrivals
// ===========================================================================

/// WHEN a turn arrives live and the same turn re-hydrates, THEN every entry SHALL
/// be the same entry: the fold is source-independent.
#[test]
fn test_golden_replay_folds_the_same_entries() -> Result<()> {
    // -- Exec
    let live = folded(&live_records());
    let replayed = folded(&replayed_records());

    // -- Check
    assert!(!live.is_empty(), "the live turn folds entries");
    assert_eq!(live, replayed, "the replay folds the same entries");
    Ok(())
}

/// WHEN a turn arrives live and the same turn re-hydrates, THEN the frame SHALL be
/// the same bytes: same record, same entry type, same `TtyView` method.
#[test]
fn test_golden_replay_paints_the_same_bytes() -> Result<()> {
    // -- Exec
    let live = frame(&live_records())?;
    let replayed = frame(&replayed_records())?;

    // -- Check
    assert!(!live.is_empty(), "the turn paints rows");
    assert_eq!(live, replayed, "a replay draws the live turn's bytes");
    Ok(())
}

/// WHEN a prompt re-hydrates, THEN its footer SHALL carry the agents, the model
/// and the stamp its live twin carried: the record's own facts, rendered by the
/// entry the record folds into.
#[test]
fn test_golden_replay_carries_the_prompt_stamps() -> Result<()> {
    // -- Setup & Fixtures
    let model = "openai/gpt-5";

    // -- Exec
    let replayed = frame(&replayed_records())?;

    // -- Check
    assert!(
        replayed.contains(&format!("coder · {model} · ")),
        "the replayed footer composes the live identities:\n{replayed}"
    );
    assert!(
        replayed.lines().any(|row| row.contains("╎ hello there")),
        "the prompt itself is the user block:\n{replayed}"
    );
    let footer_row = replayed
        .lines()
        .find(|row| row.contains("coder · "))
        .ok_or("the replayed footer draws a row")?;
    assert!(
        footer_row.starts_with("╎ "),
        "the footer keeps the user rail: {footer_row:?}"
    );
    Ok(())
}

/// WHEN a call re-hydrates, THEN its card SHALL come back through the gate's door
/// and draw the rows the live card drew: the store keeps no gate beat, and the
/// door is the same computation the gate ran.
#[test]
fn test_golden_replay_replans_the_tool_card() -> Result<()> {
    // -- Exec
    let live = frame(&live_records())?;
    let replayed = frame(&replayed_records())?;

    // -- Check
    assert!(
        replayed.contains("ls | sort"),
        "the replayed card carries the command:\n{replayed}"
    );
    let card = live
        .lines()
        .find(|row| row.contains("ls | sort"))
        .ok_or("the live card draws a row")?;
    assert_eq!(
        replayed.lines().find(|row| row.contains("ls | sort")),
        Some(card),
        "the two cards are one row"
    );
    Ok(())
}

// ===========================================================================
// Support
// ===========================================================================

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The policy both arrivals paint under: no suppression, the full content.
fn policy() -> UiPolicy {
    UiPolicy {
        quiet: false,
        verbosity: Verbosity::Normal,
        tier: ContentTier::Bodies,
    }
}

/// The stamps the prompt recorded, as the producer wrote them and the store kept
/// them.
fn stamps() -> PromptStamps {
    PromptStamps {
        millis: Some(STAMP),
        model: Some("openai/gpt-5".to_string()),
        agent: Some("coder".to_string()),
    }
}

/// The totals a completed call reports: the fixture states no price.
fn usage() -> Usage {
    Usage {
        input_tokens: 12,
        output_tokens: 8,
        total_tokens: Some(20),
        reasoning_tokens: None,
        cost: None,
        cost_complete: false,
    }
}

/// The one call both arrivals carry: a `nu` call whose card is its own command.
fn nu_call() -> ToolCall {
    ToolCall::new("nu", ToolSource::Builtin, r#"{"command":"ls | sort"}"#)
}

fn reasoning_text() -> &'static str {
    "weighing the seams"
}

fn answer_text() -> &'static str {
    "the loop renders"
}

fn notice_text() -> &'static str {
    "the session is recorded"
}

fn prompt() -> SessionRecord {
    SessionRecord::Prompt(PromptRecord {
        text: "hello there".to_string(),
        stamps: stamps(),
        task_id: None,
    })
}

fn notice() -> SessionRecord {
    SessionRecord::Notice(NoticeRecord {
        kind: NoticeKind::System,
        text: notice_text().to_string(),
    })
}

fn succeeded() -> ToolOutcome {
    ToolOutcome::Success {
        text: "a.rs\nb.rs".to_string(),
    }
}

/// One turn as the bus publishes it while it runs.
fn live_records() -> Vec<SessionRecord> {
    let call = nu_call();
    let reasoning = InferenceId::mint();
    let answer = InferenceId::mint();
    vec![
        SessionRecord::Session(SessionLifecycle::Started {
            session_id: SessionId::new("session-1"),
            hydrated: false,
        }),
        prompt(),
        SessionRecord::Inference(InferenceRecord::Started {
            inference: reasoning,
        }),
        SessionRecord::Inference(InferenceRecord::ReasoningChunk {
            inference: reasoning,
            delta: reasoning_text().to_string(),
            aggregated: reasoning_text().to_string(),
        }),
        SessionRecord::Inference(InferenceRecord::ReasoningSettled {
            inference: reasoning,
            thinking: Some(reasoning_text().to_string()),
            redacted: false,
            elapsed_millis: None,
        }),
        SessionRecord::Inference(InferenceRecord::Completed { usage: usage() }),
        SessionRecord::Tool(ToolRecord::Started { call: call.clone() }),
        // The gate's own beat: the card is the command the call names.
        SessionRecord::Permission(PermissionRecord::Requested {
            request_id: RequestId::mint(),
            call: call.clone(),
            rule_identity: "tool:nu".to_string(),
            scope: "global".to_string(),
            pattern: "*".to_string(),
            target_field: None,
            mode: None,
            summary: "{}".to_string(),
            shows_preview: true,
            preview: Some("ls | sort".to_string()),
        }),
        SessionRecord::Tool(ToolRecord::Completed {
            call,
            outcome: succeeded(),
            elapsed_millis: None,
        }),
        SessionRecord::Inference(InferenceRecord::Started { inference: answer }),
        SessionRecord::Inference(InferenceRecord::Chunk {
            inference: answer,
            delta: "the loop ".to_string(),
            aggregated: "the loop ".to_string(),
        }),
        SessionRecord::Inference(InferenceRecord::Chunk {
            inference: answer,
            delta: "renders".to_string(),
            aggregated: answer_text().to_string(),
        }),
        SessionRecord::Inference(InferenceRecord::Completed { usage: usage() }),
        notice(),
        SessionRecord::Turn(TurnRecord::Completed { duration_ms: 42 }),
    ]
}

/// The same turn as the store replays it: settled records only, no gate beat, and
/// the answer in the one chunk the store kept.
fn replayed_records() -> Vec<SessionRecord> {
    let call = nu_call();
    let reasoning = InferenceId::mint();
    let answer = InferenceId::mint();
    vec![
        SessionRecord::Session(SessionLifecycle::Started {
            session_id: SessionId::new("session-1"),
            hydrated: true,
        }),
        prompt(),
        SessionRecord::Inference(InferenceRecord::Started {
            inference: reasoning,
        }),
        SessionRecord::Inference(InferenceRecord::ReasoningSettled {
            inference: reasoning,
            thinking: Some(reasoning_text().to_string()),
            redacted: false,
            elapsed_millis: None,
        }),
        SessionRecord::Inference(InferenceRecord::Completed { usage: usage() }),
        SessionRecord::Tool(ToolRecord::Started { call: call.clone() }),
        SessionRecord::Tool(ToolRecord::Completed {
            call,
            outcome: succeeded(),
            elapsed_millis: None,
        }),
        SessionRecord::Inference(InferenceRecord::Started { inference: answer }),
        SessionRecord::Inference(InferenceRecord::Chunk {
            inference: answer,
            delta: answer_text().to_string(),
            aggregated: answer_text().to_string(),
        }),
        SessionRecord::Inference(InferenceRecord::Completed { usage: usage() }),
        notice(),
        SessionRecord::Turn(TurnRecord::Completed { duration_ms: 0 }),
    ]
}

/// One arrival's entries, folded with the working directory the mode hands the
/// surface: the base the call's own card is planned against.
fn folded(records: &[SessionRecord]) -> Vec<TranscriptEntry> {
    let mut fold = TranscriptFold::default().with_cwd(std::path::Path::new("."));
    for record in records {
        fold.fold(record);
    }
    fold.manager().entries().cloned().collect::<Vec<_>>()
}

/// One arrival's frame, as the transcript surface prints it.
fn frame(records: &[SessionRecord]) -> Result<String> {
    let mut view = TranscriptView::new(Vec::<u8>::new(), WIDTH, false, policy(), Theme::default())
        .with_cwd(".");
    for record in records {
        view.draw(RenderInput::Record(record));
    }
    Ok(view.rows().join("\n"))
}
