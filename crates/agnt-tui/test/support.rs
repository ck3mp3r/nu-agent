use std::path::PathBuf;

use agnt_kernel::PluginCommandSummary;
use agnt_render::tool_view::ToolView;
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_runtime::bus::{CommandFacts, CompactionAvailability, FactRecord, LifecycleEvent};
use agnt_runtime::protocol::events::{
    CompactionRecord, CompactionSource, InferenceId, InferenceRecord, NarrationEvent, NoticeKind,
    NoticeRecord, PromptRecord, PromptStamps, SessionId, SessionLifecycle, SessionRecord,
    SummaryStage, ToolCall, ToolOutcome, ToolRecord, TurnRecord, Usage,
};

use crate::interaction::cancel::CancelController;
use crate::interaction::reducer::RenderInput;
use crate::state::{
    ActivePicker, AppState, CommandPaletteAction, OutboundDelivery, PickerOption, PickerPayload,
};

/// Whether the pane holds a boot banner: the block it paints above the plan.
pub(crate) fn shows_boot_banner(state: &AppState) -> bool {
    !state
        .boot_chrome
        .rows(&agnt_render::transcript::render::RowContext::new(
            80, false, 0,
        ))
        .is_empty()
}

/// The money label a session's cost prints: the shared footer composition, read
/// from the cost datum the drawer answers.
pub(crate) fn cost_label(cost: &agnt_runtime::llm::SessionCost) -> Option<String> {
    use crate::view::TuiView;

    cost.cost_total()
        .map(|total| agnt_render::footer::cost_label(total.total, total.lower_bound))
}

/// Every effect the state has queued, delivered in production order through the
/// loop's own non-blocking path into a test channel.
pub(crate) fn deliver_outbound(
    state: &mut AppState,
    cancel_controller: &CancelController,
) -> Vec<agnt_runtime::orchestrator::events::OrchestratorEvent> {
    state.enqueue_pending_events(cancel_controller);
    let (event_tx, mut event_rx) = tokio::sync::mpsc::channel(256);
    while state.try_deliver_outbound(&event_tx) == OutboundDelivery::Sent {}
    let mut events = Vec::new();
    while let Ok(event) = event_rx.try_recv() {
        events.push(event);
    }
    events
}

/// Fold one stream record through the reducer, exactly as the render loop does.
pub(crate) fn fold_record(state: &mut AppState, record: SessionRecord) -> bool {
    state.reduce(RenderInput::Record(&record), None)
}

/// Fold one narration event through the reducer.
pub(crate) fn fold_narration(state: &mut AppState, event: NarrationEvent) -> bool {
    state.reduce(RenderInput::Narration(&event), None)
}

/// The turn-end step the strict spine carries: published on a successful turn
/// and on a cancelled one, and never dropped.
pub(crate) fn spine_turn_completed() -> LifecycleEvent {
    LifecycleEvent::TurnCompleted {
        task_id: None,
        duration_ms: 0,
    }
}

/// Fold the spine's turn-end step through the reducer, exactly as the render
/// loop does. This is the live release; the ring's `TurnRecord::Completed` is
/// display-only.
pub(crate) fn fold_turn_completed(state: &mut AppState) -> bool {
    let event = spine_turn_completed();
    state.reduce(RenderInput::Lifecycle(&event), None)
}

/// The pair the runtime publishes when both gated commands have work to do.
///
/// A surface offers `/compact` or `/uncompact` only after the runtime answers:
/// the pre-fact default dims both. A test that drives a gated command therefore
/// folds this pair first, as the runtime does when a session attaches.
pub(crate) fn both_commands_available() -> CommandFacts {
    CommandFacts {
        compact: CompactionAvailability::Available,
        uncompact: CompactionAvailability::Available,
    }
}

/// One planned block carrying `entry`'s rows at `width`.
pub(crate) fn entry_item(
    entry: &TranscriptEntry,
    width: usize,
) -> agnt_render::planner::PlannedItem {
    use agnt_render::transcript::render::{FamilyRender, RowContext};

    let rows = entry.rows(&RowContext::new(width, false, 0));
    agnt_render::planner::PlannedItem {
        index: 0,
        entry: Some(agnt_render::planner::EntryFamily::of(entry)),
        rect: agnt_render::RowRect::new(0, width, rows.len()),
        rows,
    }
}

/// The rows one entry's block spans at `width`, under a closed rail.
pub(crate) fn entry_rows(entry: &TranscriptEntry, width: usize) -> usize {
    entry_item(entry, width).rows.len()
}

/// Paint one entry's block at `rect` into `backend`.
pub(crate) fn paint_entry(
    backend: &mut crate::widgets::RatatuiBackend,
    entry: &TranscriptEntry,
    rect: agnt_render::RowRect,
    theme: &agnt_render::Theme,
) {
    use agnt_render::TranscriptBackend;

    let mut block = entry_item(entry, rect.width);
    block.rect = rect;
    backend.paint_item(&block, theme);
}

/// The description the fixtures' `team` command carries.
pub(crate) const TEAM_DESCRIPTION: &str = "Coordinate the team on the request.";

/// The fact the host publishes for a plugin it loaded, whose row declares
/// `commands`: each pair is a command's name and the description beside it.
pub(crate) fn plugin_loaded(name: &str, commands: &[(&str, &str)]) -> FactRecord {
    FactRecord::PluginLoaded {
        name: name.to_string(),
        version: "0.1.0".to_string(),
        capabilities: Vec::new(),
        tools: Vec::new(),
        commands: commands
            .iter()
            .map(|(name, description)| PluginCommandSummary {
                name: name.to_string(),
                description: description.to_string(),
            })
            .collect(),
    }
}

/// The prompt record a surface submission produces.
pub(crate) fn prompt_record(
    text: impl Into<String>,
    millis: Option<i64>,
    model: Option<String>,
    agent: Option<String>,
) -> SessionRecord {
    SessionRecord::Prompt(PromptRecord {
        text: text.into(),
        stamps: PromptStamps {
            millis,
            model,
            agent,
        },
        task_id: None,
    })
}

/// The prompt record a peer's arrival produces: it carries the task whose turn
/// answers it.
pub(crate) fn peer_prompt_record(
    text: impl Into<String>,
    millis: Option<i64>,
    model: Option<String>,
    agent: Option<String>,
    task_id: &str,
) -> SessionRecord {
    SessionRecord::Prompt(PromptRecord {
        text: text.into(),
        stamps: PromptStamps {
            millis,
            model,
            agent,
        },
        task_id: Some(task_id.to_string()),
    })
}

/// The call identity a fixture's streamed records share.
///
/// A fixture models one call: its `Started` and every chunk it streams name the
/// same call, exactly as the producer publishes them. A test that drives a
/// second call mints one with [`InferenceId::mint`].
pub(crate) fn inference() -> InferenceId {
    static FIXTURE_CALL: std::sync::OnceLock<InferenceId> = std::sync::OnceLock::new();
    *FIXTURE_CALL.get_or_init(InferenceId::mint)
}

/// The record that opens an inference call.
///
/// A start opens a NEW call, so it mints its own identity: a fixture that
/// streams chunks of one call writes the record with [`inference`] instead.
pub(crate) fn inference_started() -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Started {
        inference: InferenceId::mint(),
    })
}

/// The record that closes an inference call with its usage totals.
pub(crate) fn inference_completed(
    input_tokens: u64,
    output_tokens: u64,
    total_tokens: Option<u64>,
    cost: Option<f64>,
    cost_complete: bool,
) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Completed {
        usage: Usage {
            input_tokens,
            output_tokens,
            total_tokens,
            reasoning_tokens: None,
            cost,
            cost_complete,
        },
    })
}

/// The record that stops an inference call before it completes.
pub(crate) fn inference_stopped(reason: impl Into<String>) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Stopped {
        cause: agnt_runtime::protocol::events::StopCause::Other,
        reason: reason.into(),
    })
}

/// The record that stops an inference call with the cause its producer chose:
/// the fold routes on this cause, never on the reason text.
pub(crate) fn inference_stopped_with_cause(
    cause: agnt_runtime::protocol::events::StopCause,
    reason: impl Into<String>,
) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Stopped {
        cause,
        reason: reason.into(),
    })
}

/// One streamed inference delta, narrated.
pub(crate) fn inference_chunk(
    delta: impl Into<String>,
    aggregated: impl Into<String>,
) -> NarrationEvent {
    NarrationEvent::InferenceChunk {
        inference: inference(),
        delta: delta.into(),
        aggregated: aggregated.into(),
    }
}

/// A user-facing message, narrated.
pub(crate) fn system_message(kind: NoticeKind, text: impl Into<String>) -> NarrationEvent {
    NarrationEvent::SystemMessage {
        kind,
        text: text.into(),
    }
}

/// The record that closes a turn.
pub(crate) fn turn_completed(duration_ms: u64) -> SessionRecord {
    SessionRecord::Turn(TurnRecord::Completed { duration_ms })
}

/// The record the runtime publishes when it mints a session with no history
/// loaded: the `/new` mint.
pub(crate) fn session_started_new() -> SessionRecord {
    SessionRecord::Session(SessionLifecycle::Started {
        session_id: SessionId::new("sess-0000000000000001"),
        hydrated: false,
    })
}

/// The record the runtime publishes when a session starts with the history it
/// resumed already loaded.
pub(crate) fn session_started_resumed() -> SessionRecord {
    SessionRecord::Session(SessionLifecycle::Started {
        session_id: SessionId::new("sess-0000000000000001"),
        hydrated: true,
    })
}

/// The record the runtime publishes when the active session switches.
pub(crate) fn session_switched() -> SessionRecord {
    SessionRecord::Session(SessionLifecycle::Switched {
        from: Some(SessionId::new("sess-0000000000000001")),
        to: SessionId::new("sess-0000000000000002"),
    })
}

/// The record the runtime publishes when the active agent switches.
pub(crate) fn session_agent_switched() -> SessionRecord {
    SessionRecord::Session(SessionLifecycle::AgentSwitched {
        from: None,
        to: "coder".to_string(),
    })
}

/// The record the runtime publishes when the active model switches.
pub(crate) fn session_model_switched() -> SessionRecord {
    SessionRecord::Session(SessionLifecycle::ModelSwitched {
        from: "mock-model".to_string(),
        to: "other-model".to_string(),
    })
}

/// The record the runtime publishes when the session closes.
pub(crate) fn session_ended() -> SessionRecord {
    SessionRecord::Session(SessionLifecycle::Ended {
        session_id: SessionId::new("sess-0000000000000001"),
    })
}

/// The record that opens a tool call.
pub(crate) fn tool_started(call: ToolCall) -> SessionRecord {
    SessionRecord::Tool(ToolRecord::Started { call })
}

/// The record that settles a tool call.
pub(crate) fn tool_completed(call: ToolCall, outcome: ToolOutcome) -> SessionRecord {
    SessionRecord::Tool(ToolRecord::Completed {
        call,
        outcome,
        elapsed_millis: Some(5),
    })
}

/// The record that opens a compaction sweep.
pub(crate) fn compaction_started(source: CompactionSource) -> SessionRecord {
    SessionRecord::Compaction(CompactionRecord::Started { source })
}

/// One streamed compaction-summary delta of the pass the record names.
pub(crate) fn compaction_summary_chunk_at(
    source: CompactionSource,
    stage: SummaryStage,
    delta: impl Into<String>,
    aggregated: impl Into<String>,
) -> SessionRecord {
    SessionRecord::Compaction(CompactionRecord::SummaryChunk {
        source,
        stage,
        delta: delta.into(),
        aggregated: aggregated.into(),
    })
}

/// One streamed compaction-summary delta of the history pass.
pub(crate) fn compaction_summary_chunk(
    source: CompactionSource,
    delta: impl Into<String>,
    aggregated: impl Into<String>,
) -> SessionRecord {
    compaction_summary_chunk_at(source, SummaryStage::History, delta, aggregated)
}

/// The record that finishes a compaction sweep.
pub(crate) fn compaction_completed(
    source: CompactionSource,
    summary: impl Into<String>,
) -> SessionRecord {
    SessionRecord::Compaction(CompactionRecord::Completed {
        source: Some(source),
        summary: summary.into(),
    })
}

/// The record that fails a compaction sweep.
pub(crate) fn compaction_failed(
    source: CompactionSource,
    message: impl Into<String>,
) -> SessionRecord {
    SessionRecord::Compaction(CompactionRecord::Failed {
        source,
        message: message.into(),
    })
}

// region:    --- Reload logs

// One persisted row, as the reload decodes it: the record log a resumed session
// folds. The builders mirror the decode's own shapes, so a fixture hands the
// fold exactly what a store's rows hand it.

/// The record log a reload decodes from one stored prompt.
pub(crate) fn reloaded_prompt(text: impl Into<String>) -> Vec<SessionRecord> {
    vec![prompt_record(text, None, None, None)]
}

/// The record log a reload decodes from one stored prompt whose turn recorded
/// its submit instant and the identities it ran under.
pub(crate) fn reloaded_prompt_stamped(
    text: impl Into<String>,
    millis: i64,
    model: &str,
    agent: &str,
) -> Vec<SessionRecord> {
    vec![prompt_record(
        text,
        Some(millis),
        Some(model.to_string()),
        Some(agent.to_string()),
    )]
}

/// The record log a reload decodes from one stored assistant text: the call
/// opened, the whole text in both chunk fields, and the call completed with no
/// totals.
pub(crate) fn reloaded_assistant(text: impl Into<String>) -> Vec<SessionRecord> {
    reloaded_assistant_usage(text, 0, 0, None)
}

/// The record log a reload decodes from one stored assistant text, with the
/// totals the store recorded for its call.
pub(crate) fn reloaded_assistant_totals(
    text: impl Into<String>,
    input_tokens: u64,
    output_tokens: u64,
    total_tokens: u64,
) -> Vec<SessionRecord> {
    reloaded_assistant_usage(text, input_tokens, output_tokens, Some(total_tokens))
}

/// The record log a reload decodes from one stored call: its start and its
/// completion, with no elapsed measure and the outcome the store recorded.
pub(crate) fn reloaded_tool(
    name: impl Into<String>,
    arguments: &str,
    outcome: ToolOutcome,
) -> Vec<SessionRecord> {
    // The store records no source for a call: a reloaded call carries none.
    let call = ToolCall::new(name.into(), agnt_kernel::ToolSource::Unknown, arguments);
    vec![
        tool_started(call.clone()),
        SessionRecord::Tool(ToolRecord::Completed {
            call,
            outcome,
            elapsed_millis: None,
        }),
    ]
}

/// The record log a reload decodes from one stored compaction summary.
pub(crate) fn reloaded_compaction(summary: impl Into<String>) -> Vec<SessionRecord> {
    vec![SessionRecord::Compaction(CompactionRecord::Completed {
        // The store persists the summary, not where the sweep came from.
        source: None,
        summary: summary.into(),
    })]
}

/// The record log a reload decodes from one stored system line.
pub(crate) fn reloaded_notice(text: impl Into<String>) -> Vec<SessionRecord> {
    vec![SessionRecord::Notice(NoticeRecord {
        kind: NoticeKind::System,
        text: text.into(),
    })]
}

/// The turn-at-rest marker a reload's log carries at every turn boundary.
pub(crate) fn reloaded_turn_end() -> Vec<SessionRecord> {
    vec![turn_completed(0)]
}

/// The one log a reload hands the fold, from the per-row logs that make it.
pub(crate) fn reload_log(rows: impl IntoIterator<Item = Vec<SessionRecord>>) -> Vec<SessionRecord> {
    rows.into_iter().flatten().collect()
}

/// The totals a reloaded call reports: none. The store keeps no usage, and an
/// absent total stays absent rather than collapsing to zero.
fn unrecorded_usage() -> Usage {
    Usage {
        input_tokens: 0,
        output_tokens: 0,
        total_tokens: None,
        reasoning_tokens: None,
        cost: None,
        cost_complete: false,
    }
}

/// The record log one stored assistant text is, with the totals its call
/// recorded.
fn reloaded_assistant_usage(
    text: impl Into<String>,
    input_tokens: u64,
    output_tokens: u64,
    total_tokens: Option<u64>,
) -> Vec<SessionRecord> {
    let inference = InferenceId::mint();
    let text = text.into();
    vec![
        SessionRecord::Inference(InferenceRecord::Started { inference }),
        SessionRecord::Inference(InferenceRecord::Chunk {
            inference,
            delta: text.clone(),
            aggregated: text,
        }),
        SessionRecord::Inference(InferenceRecord::Completed {
            usage: Usage {
                input_tokens,
                output_tokens,
                total_tokens,
                ..unrecorded_usage()
            },
        }),
    ]
}

// endregion: --- Reload logs

/// Flatten one entry to plain text: the markdown body, the tool call line,
/// the task call line, or the notice/banner text.
pub(crate) fn entry_text(entry: &TranscriptEntry) -> String {
    match entry {
        TranscriptEntry::Message(message) => message.markdown.clone(),
        TranscriptEntry::Tool(tool) => tool.call.call_line(),
        TranscriptEntry::Task(task) => format!("{} · {}", task.name, task.summary),
        TranscriptEntry::Reasoning(reasoning) => {
            let summary = reasoning.summary();
            if summary.is_empty() {
                "Thinking".to_string()
            } else {
                format!("Thinking · {summary}")
            }
        }
        TranscriptEntry::Notice(notice) => notice.text.clone(),
        TranscriptEntry::Banner(banner) => banner.text.clone(),
    }
}

pub(crate) fn markdown_fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../agnt-render/src/fixtures/markdown")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "failed to read markdown fixture {}: {error}",
            path.display()
        )
    })
}

/// A canonical palette color as the terminal color that paints it.
pub(crate) fn terminal_color(color: agnt_render::Color) -> ratatui::style::Color {
    ratatui::style::Color::Rgb(color.r, color.g, color.b)
}

/// A canonical color for a test fixture: the theme's own constructor is private
/// to its crate, and the fields are the public data.
pub(crate) fn rgb(r: u8, g: u8, b: u8) -> agnt_render::Color {
    agnt_render::Color { r, g, b }
}

pub(crate) fn open_command_palette_for_test(state: &mut AppState) {
    state.info_panel = None;
    let entry = state.picker.open(ActivePicker::CommandPalette);
    entry.state.options = CommandPaletteAction::PALETTE_ACTIONS
        .iter()
        .map(|a| PickerOption {
            id: a.label().to_string(),
            display: a.label().to_string(),
            search_text: a.label().to_string(),
            section: None,
            sort_key: Vec::new(),
            payload: PickerPayload::Command(*a),
        })
        .collect();
}
