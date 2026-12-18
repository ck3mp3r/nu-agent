//! LLM domain: LLM turn lifecycle events — the phase transition on start, the
//! token accounting on completion, and the drawer's echo filter.
//!
//! The streamed blocks themselves are the record fold's: this state owns what is
//! the surface's alone.

use agnt_render::transcript::ir::{ContentLine, DiffLineKind, raw_unidiff_header};
use agnt_render::transcript::markdown::render_markdown_lines;
use agnt_runtime::protocol::events::Usage;

use super::transcript_store::TranscriptStore;
use super::{StatusMessageKind, StatusState, UiPhase};

/// LLM-domain decisions that belong to the surface alone: the phase a call moves,
/// the status marker it retires, the usage it records, and the echo filter the
/// streamed text passes through before it becomes an entry.
#[derive(Debug, Clone, Default)]
pub struct LlmState;

impl LlmState {
    /// Fold an `InferenceStarted` record: the surface is busy for the call's turn.
    pub fn started(
        &mut self,
        status: &mut StatusState,
        phase: &mut UiPhase,
        input_locked: &mut bool,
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
        true
    }

    /// Fold an `InferenceCompleted` record: record the call's usage totals.
    ///
    /// The call's lanes close in the record fold; only the surface's own
    /// accounting is here.
    pub fn completed(&mut self, status: &mut StatusState, usage: &Usage) -> bool {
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
    /// The text that repeats what a tool entry already shows is already on
    /// screen, so it is not stored a second time: the streamed block is cut back
    /// to where it opened, and the next delta opens it again. Two gates, as the
    /// drawer always had them. The raw text must open a unified diff at column 0
    /// — the owner's [`raw_unidiff_header`] grammar, read off the chunk's content
    /// and never off a rendered frame — because a diff body without a header
    /// line is prose a reader expects to see. Only then is the whole aggregate
    /// projected, and the answer is memoized for the paint window: a burst of
    /// chunks pays one projection, not one per chunk.
    pub(crate) fn repeats_nearest_tool_diff(
        &self,
        store: &mut TranscriptStore,
        trimmed: &str,
    ) -> bool {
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
