//! LLM domain: LLM turn lifecycle events — phase transition on start, token
//! accounting on completion, and streaming assistant message rendering with the
//! diff-regurgitation matcher.

use agnt_render::transcript::entry::{MessageEntry, TranscriptEntry};
use agnt_render::transcript::ir::{ContentLine, DiffLineKind, MessageRole, raw_unidiff_header};
use agnt_render::transcript::markdown::render_markdown_lines;
use agnt_render::transcript::renderer::ItemStatus;
use agnt_runtime::protocol::events::{InferenceId, StopCause, Usage};

use super::transcript_store::TranscriptStore;
use super::{ScrollState, StatusMessageKind, StatusState, UiPhase};

/// LLM-domain decisions extracted from the former `reduce_ui_event_impl` LLM
/// arms. The streaming cursor lives in [`TranscriptStore`]
/// ([`TranscriptStore::assistant_stream_start`]) because it is an index into
/// the transcript entries and eviction must shift it on every push.
#[derive(Debug, Clone, Default)]
pub struct LlmState;

impl LlmState {
    /// Fold an `InferenceStarted` record: the call whose block chunks fill.
    pub fn started(
        &mut self,
        store: &mut TranscriptStore,
        status: &mut StatusState,
        phase: &mut UiPhase,
        input_locked: &mut bool,
        inference: InferenceId,
    ) -> bool {
        self.handle_start(store, status, phase, input_locked, inference)
    }

    /// Fold an `InferenceCompleted` event: record the call's usage and stop the
    /// call's rail.
    ///
    /// A call whose canonical content carried no reasoning block publishes no
    /// settle, so this is where that rail stops. The boundary stays open: a
    /// retried attempt's reset still cuts the rail this call opened.
    pub fn completed(
        &mut self,
        store: &mut TranscriptStore,
        status: &mut StatusState,
        usage: &Usage,
    ) -> bool {
        store.finish_open_reasoning_rail(ItemStatus::Done);
        handle_llm_end(
            status,
            usage.input_tokens,
            usage.output_tokens,
            usage.total_tokens,
            usage.reasoning_tokens,
            usage.cost,
            usage.cost_complete,
        )
    }

    /// Fold an `InferenceChunk` event: re-render the streamed assistant block
    /// from the accumulated text the event carries, in the block of the call
    /// the event names.
    pub(crate) fn chunk(
        &mut self,
        store: &mut TranscriptStore,
        scroll: &mut ScrollState,
        inference: InferenceId,
        aggregated: &str,
    ) -> bool {
        log::trace!(
            "reducer: InferenceChunk aggregated_len={}",
            aggregated.len()
        );
        self.assistant_message(store, scroll, inference, aggregated)
    }

    /// Fold a `ReasoningChunk` event: the rail of the call the event names.
    ///
    /// The rail is one entry for the call's whole reasoning: the first chunk opens
    /// it and every chunk writes the accumulated text into it in place, so a rail
    /// the surface opened draws the reasoning live. The measure waits for the frame.
    pub(crate) fn reasoning_chunk(
        &mut self,
        store: &mut TranscriptStore,
        scroll: &mut ScrollState,
        inference: InferenceId,
        aggregated: &str,
    ) -> bool {
        if aggregated.trim().is_empty() {
            return false;
        }
        let pushed = store.open_reasoning_rail(inference);
        if pushed {
            scroll.scroll_transcript_to_bottom();
        }
        store.fold_reasoning_text(aggregated.to_string())
    }

    /// Fold a `ReasoningSettled` record: the rail stops and shows what the call
    /// settled with.
    ///
    /// A call whose blocks were all redacted streamed no delta, so this is where
    /// its rail is born — already settled, with the withheld placeholder.
    pub(crate) fn reasoning_settled(
        &mut self,
        store: &mut TranscriptStore,
        scroll: &mut ScrollState,
        inference: InferenceId,
        thinking: Option<String>,
        redacted: bool,
        elapsed_millis: Option<u64>,
    ) -> bool {
        store.settle_reasoning_rail(inference, thinking, redacted, elapsed_millis);
        scroll.scroll_transcript_to_bottom();
        true
    }

    /// Discard the block the active call streamed so far.
    ///
    /// A retried call's output was provisional: the retry replaces it, so both
    /// lanes are cut back to where the call opened — the answer block and the
    /// reasoning rail — and both cursors close. Nothing is pushed and the scroll
    /// is left alone. Returns whether a lane was open, so the surface repaints
    /// only when something changed.
    pub(crate) fn discard_streamed(&mut self, store: &mut TranscriptStore) -> bool {
        let start = match (store.assistant_stream_start, store.reasoning_stream_start) {
            (Some(answer), Some(reasoning)) => Some(answer.min(reasoning)),
            (answer, reasoning) => answer.or(reasoning),
        };
        let Some(start) = start else {
            return false;
        };
        store.truncate(start);
        store.close_assistant_stream();
        store.close_reasoning_stream();
        true
    }

    /// Fold an `InferenceStopped` record: render the stop record.
    ///
    /// The routing reads the closed `StopCause`, never the text. A
    /// `UserCancelled` stop becomes a brief Notice-kind status marker carrying
    /// the record's reason text: it leaves the transcript, keeps the streamed
    /// blocks, and leaves the scroll position alone. Any other cause's reason is
    /// APPENDED as a new transcript entry — never routed through the
    /// `assistant_message` dedup path, which would truncate the streamed block
    /// (Fix 2 of the repetition stop UX). The streaming cursor is cleared so the
    /// streamed block stays intact and any later assistant message starts a
    /// fresh block.
    pub fn stopped(
        &mut self,
        store: &mut TranscriptStore,
        status: &mut StatusState,
        scroll: &mut ScrollState,
        reason: &str,
        cause: StopCause,
    ) -> bool {
        let trimmed = reason.trim();
        // The call that was thinking is over, so its rail must not keep a spinner:
        // the reasoning it streamed is not settled content, and a stopped call
        // shows it as cancelled.
        store.close_open_reasoning_rail(ItemStatus::Cancelled);
        if matches!(cause, StopCause::UserCancelled) {
            // The user-cancel notice belongs in the status bar, not the
            // transcript: keep the streamed blocks, push nothing, and leave
            // the scroll position alone. The notice carries the record's
            // reason text.
            store.close_assistant_stream();
            status.message.set_notice(trimmed);
            return true;
        }
        // Close the in-progress streamed entry: push_entry's unified spacer
        // rule separates it from the notice, and the cursor resets so nothing
        // later truncates it.
        store.close_assistant_stream();
        scroll.scroll_transcript_to_bottom();
        store.push_entry(TranscriptEntry::Message(MessageEntry {
            role: MessageRole::Assistant,
            markdown: trimmed.to_string(),
            timestamp_millis: None,
            model: None,
            agent: None,
        }));
        true
    }

    fn handle_start(
        &mut self,
        store: &mut TranscriptStore,
        status: &mut StatusState,
        phase: &mut UiPhase,
        input_locked: &mut bool,
        inference: InferenceId,
    ) -> bool {
        if *phase == UiPhase::Idle {
            *phase = UiPhase::Busy;
            *input_locked = true;
        }
        // A Notice marker (the user-cancel stop marker) has no TTL, so the
        // next turn start is what retires it. Only Notice is cleared here: a
        // Warning keeps its own TTL and a Neutral message its own expiry.
        if status.message.kind() == StatusMessageKind::Notice {
            status.message.clear();
        }
        // The call whose block this start opens. A chunk of the same call that
        // folded first already opened it — the text lane drains before the event
        // lane — so a matching key keeps the entry the chunk rendered instead of
        // orphaning it, and a new call closes the block before it.
        store.key_assistant_stream(inference);
        true
    }

    /// Fold one `InferenceChunk` into the streamed assistant block.
    ///
    /// The block is one entry for the whole call: a chunk replaces its markdown
    /// in place and defers the measure to the frame that paints it, so a burst
    /// of chunks costs one markdown projection per painted frame instead of one
    /// per arrival.
    fn assistant_message(
        &mut self,
        store: &mut TranscriptStore,
        scroll: &mut ScrollState,
        inference: InferenceId,
        text: &str,
    ) -> bool {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return false;
        }

        // A chunk of a call the open block does not belong to closes that block
        // and names its own: the chunk that closed it may belong to a call whose
        // records have not folded yet, and the call it names must render into a
        // block of its own rather than truncate the answer before it.
        store.key_assistant_stream(inference);

        // If this is the first delta, record where the message starts. The
        // planner's separator rule separates the streamed entry from whatever
        // precedes it (tool entry or previous turn).
        if store.assistant_stream_start.is_none() {
            store.assistant_stream_start = Some(store.len());
        }
        let Some(start) = store.assistant_stream_start else {
            return false;
        };

        // A text that repeats what a tool entry already shows is already on
        // screen, so it is not stored a second time. Dropping the block is what
        // the rebuild path did: nothing is stored.
        if self.repeats_nearest_tool_diff(store, trimmed) {
            store.truncate(start);
            return false;
        }

        // Always follow tail with ListState
        scroll.scroll_transcript_to_bottom();
        store.fold_stream_markdown_at(start, trimmed.to_string());
        true
    }
}

fn handle_llm_end(
    status: &mut StatusState,
    input_tokens: u64,
    output_tokens: u64,
    total_tokens: Option<u64>,
    reasoning_tokens: Option<u64>,
    cost: Option<f64>,
    cost_complete: bool,
) -> bool {
    status
        .tokens
        .record_token_usage(input_tokens, output_tokens, total_tokens, reasoning_tokens);
    status.tokens.session_cost.record(cost, cost_complete);
    true
}

// region:    --- Support

impl LlmState {
    /// The authored prose a model writes above a diff it repeats: a bare label,
    /// in either spelling it uses. Content, not structure — the drawer keeps
    /// them as named tolerances so the decorated echo it always hid stays
    /// hidden.
    const DRY_RUN_LABELS: [&'static str; 2] = ["dry-run diff", "dry run diff"];

    /// Whether the streamed text repeats the nearest tool entry's diff.
    ///
    /// Two gates, as the drawer always had them. The raw text must open a
    /// unified diff at column 0 — the owner's [`raw_unidiff_header`] grammar,
    /// read off the chunk's content and never off a rendered frame — because a
    /// diff body without a header line is prose a reader expects to see. Only
    /// then is the whole aggregate projected, and the answer is memoized for the
    /// paint window: a burst of chunks pays one projection, not one per chunk.
    fn repeats_nearest_tool_diff(&self, store: &mut TranscriptStore, trimmed: &str) -> bool {
        if !trimmed.lines().any(raw_unidiff_header) {
            return false;
        }
        if let Some(answer) = store.diff_gate() {
            return answer;
        }
        let started = std::time::Instant::now();
        let projected = render_markdown_lines(trimmed, None);
        store.record_diff_gate_cost(started.elapsed().as_millis());
        let repeats = self.rows_repeat_nearest_tool_diff(store, &projected);
        store.set_diff_gate(repeats);
        repeats
    }

    /// Whether every projected row is a line of the nearest tool entry's diff.
    ///
    /// The row kinds decide the signature: only a hunk header or a file header
    /// makes the text a diff, so diff-shaped prose and the no-newline marker do
    /// not qualify. The rows' comparison text comes from the owner
    /// ([`ContentLine::replay_row_text`]) — the drawer never splits its own
    /// frame glyph here.
    fn rows_repeat_nearest_tool_diff(&self, store: &TranscriptStore, rows: &[ContentLine]) -> bool {
        let mut candidate: Vec<String> = Vec::with_capacity(rows.len());
        let mut opens_a_diff = false;
        for row in rows {
            let line = ContentLine::replay_row_text(row);
            if !line.is_empty() {
                candidate.push(line);
            }
            let kind = ContentLine::diff_row_kind(row);
            opens_a_diff |= kind == DiffLineKind::HunkHeader || kind == DiffLineKind::FileHeader;
        }
        if candidate.is_empty() || !opens_a_diff {
            return false;
        }
        let Some(reference) = store.nearest_tool_diff_lines() else {
            return false;
        };
        candidate
            .iter()
            .all(|line| reference.contains(line) || Self::is_echo_decoration(line))
    }

    /// Whether a row is decoration a model writes around a repeated diff: a bare
    /// `dry-run diff` label, or a line that introduces what follows.
    fn is_echo_decoration(line: &str) -> bool {
        line.ends_with(':')
            || Self::DRY_RUN_LABELS
                .iter()
                .any(|label| line.eq_ignore_ascii_case(label))
    }
}

// endregion: --- Support
