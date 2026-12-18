//! The record constructors a decoded part is made of: the inference call that
//! frames a text or thinking block, the turn-at-rest marker, and the compaction
//! summary rig-memory spliced into the transcript.

// region:    --- Modules

use agnt_kernel::{InferenceId, InferenceRecord, SessionRecord, TurnRecord, Usage};
use rig::conversation::Author;

// endregion: --- Modules

// region:    --- Support

/// The record log one persisted assistant text is: its completion call opened,
/// carrying the whole text in both fields (the store keeps the text, never the
/// stream), and completed with no totals.
pub(super) fn text_completion(text: String) -> Vec<SessionRecord> {
    let inference = InferenceId::mint();
    vec![
        SessionRecord::Inference(InferenceRecord::Started { inference }),
        SessionRecord::Inference(InferenceRecord::Chunk {
            inference,
            delta: text.clone(),
            aggregated: text,
        }),
        SessionRecord::Inference(InferenceRecord::Completed {
            usage: unrecorded_usage(),
        }),
    ]
}

/// The record log one persisted thinking block is: its completion call opened,
/// the block settled, and the call completed with no totals.
///
/// A withheld block carries its flag and no text, so the replayed rail draws the
/// placeholder rather than a spinner.
pub(super) fn reasoning_settled(text: &str, redacted: bool) -> Vec<SessionRecord> {
    let inference = InferenceId::mint();
    vec![
        SessionRecord::Inference(InferenceRecord::Started { inference }),
        SessionRecord::Inference(InferenceRecord::ReasoningSettled {
            inference,
            thinking: (!text.is_empty()).then(|| text.to_string()),
            redacted,
            // The store keeps the block, not its timing: a replayed rail shows
            // no elapsed.
            elapsed_millis: None,
        }),
        SessionRecord::Inference(InferenceRecord::Completed {
            usage: unrecorded_usage(),
        }),
    ]
}

/// The totals a reloaded call reports: none. The store keeps no usage, and an
/// absent total stays absent rather than collapsing to zero.
fn unrecorded_usage() -> Usage {
    Usage {
        input_tokens: 0,
        output_tokens: 0,
        total_tokens: None,
        reasoning_tokens: None,
        // A reloaded call carries no price: the store recorded the totals, not
        // what the call cost.
        cost: None,
        cost_complete: false,
    }
}

/// The turn-at-rest marker the log carries.
///
/// The store persists messages, not turn boundaries: a prompt opens a turn and
/// the next one closes it. The wall clock is the one figure a reload cannot
/// reconstruct, and it reports zero.
pub(super) fn turn_boundary() -> SessionRecord {
    SessionRecord::Turn(TurnRecord::Completed { duration_ms: 0 })
}

/// The headline rig-memory put above the summary it spliced in before 0.47, a
/// frame no live store writes now that a legacy store is refused. The frame
/// 0.47 writes opens with a different line, which
/// [`rig_memory::SummaryState::read`] strips.
const SUMMARY_HEADLINE: &str =
    "The conversation before this point was compacted into this summary:";

/// The summary `text` carries, when the entry is a compaction summary.
///
/// The entry author is the primary signal. A store that lost the author (an
/// older entry, written before it was recorded) is still recognised by the
/// wrapper shape rig-memory writes. Any other text is the user's own and
/// yields `None`.
pub(super) fn compaction_summary(text: &str, author: Option<&Author>) -> Option<String> {
    if author == Some(&rig_memory::summary_author()) {
        return Some(authored_summary(text));
    }
    summary_body(text)
}

/// The summary an authored entry holds, without the storage frame around it.
///
/// rig's own reader strips the frame it writes and splits the file lists off;
/// the summary it returns is the model's text, which is what the row shows. A
/// frame that carries file lists and no summary text reads back with an empty
/// summary; then the stored `text` is kept whole, so the row never renders
/// empty.
fn authored_summary(text: &str) -> String {
    let state = rig_memory::SummaryState::read(text);
    // The reader hands back the text itself when it finds no frame of its own:
    // then a pre-0.47 store wrote the frame the legacy shim reads.
    if state.summary == text {
        return summary_body(text).unwrap_or_else(|| text.to_string());
    }
    if state.summary.trim().is_empty() {
        return text.to_string();
    }
    state.summary
}

/// The summary rig-memory's wrapper holds: the text between its `<summary>`
/// line and the first `</summary>` line. The tracked sections that follow the
/// closing tag are the model's context, not the summary, so they are dropped.
///
/// `None` when `text` is not the wrapper: the headline must be the first line,
/// and the closing tag must follow the opening one.
fn summary_body(text: &str) -> Option<String> {
    let mut lines = text.split('\n');
    if lines.next() != Some(SUMMARY_HEADLINE) {
        return None;
    }
    let rest: Vec<&str> = lines.collect();
    let open = rest.iter().position(|line| *line == "<summary>")?;
    let close = rest.iter().position(|line| *line == "</summary>")?;
    if open >= close {
        return None;
    }
    Some(rest[open + 1..close].join("\n"))
}

// endregion: --- Support
