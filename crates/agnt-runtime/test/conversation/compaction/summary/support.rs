//! Shared fixtures for the summary template and preamble test modules.
//!
//! Builds the requests the templates are read off, and reads a request's system
//! message and prompt back out.

use crate::conversation::compaction::compactor::resolve_model_spec;
use crate::conversation::compaction::summary;
use crate::types::{Message, UserContent};
use rig::catalog::ModelSpec;
use rig::completion::CompletionRequest;
use rig_memory::{CompactionSettings, SummaryState};

/// Test result alias per AGENTS.md: tests use `.ok_or("...")?`.
type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Test Support

/// The spec every request is built against: a registered provider with a window
/// wide enough for the default reserve and the summary budget.
pub(super) fn test_spec() -> Result<ModelSpec> {
    resolve_model_spec("openai", "gpt-4o", Some(200_000), Some(1_024), None)
        .ok_or_else(|| "openai should resolve to a registered provider id".into())
}

/// A short slice whose serialized form fits the spec, so no fit rule fires.
pub(super) fn slice() -> [Message; 2] {
    [
        Message::user("first question"),
        Message::assistant("first answer"),
    ]
}

/// A previous summary, as the update path receives it.
pub(super) fn previous() -> SummaryState {
    SummaryState {
        summary: "## Goal\nShip the resolver fix".to_owned(),
        ..SummaryState::default()
    }
}

/// The history request for `slice()` with no previous summary.
pub(super) fn history_request() -> Result<CompletionRequest> {
    Ok(summary::history_request(
        &slice(),
        None,
        "",
        None,
        &test_spec()?,
        CompactionSettings::default(),
    )?)
}

/// The history request for `slice()` updating `previous()`.
pub(super) fn update_request() -> Result<CompletionRequest> {
    let previous = previous();
    Ok(summary::history_request(
        &slice(),
        Some(&previous),
        "",
        None,
        &test_spec()?,
        CompactionSettings::default(),
    )?)
}

/// The turn-prefix request for `slice()`.
pub(super) fn turn_prefix_request() -> Result<CompletionRequest> {
    Ok(summary::turn_prefix_request(
        &slice(),
        "",
        None,
        &test_spec()?,
        CompactionSettings::default(),
    )?)
}

/// The history request for `slice()` under `preamble`.
pub(super) fn history_request_with_preamble(preamble: &str) -> Result<CompletionRequest> {
    Ok(summary::history_request(
        &slice(),
        None,
        "",
        Some(preamble),
        &test_spec()?,
        CompactionSettings::default(),
    )?)
}

/// The turn-prefix request for `slice()` under `preamble`.
pub(super) fn turn_prefix_request_with_preamble(preamble: &str) -> Result<CompletionRequest> {
    Ok(summary::turn_prefix_request(
        &slice(),
        "",
        Some(preamble),
        &test_spec()?,
        CompactionSettings::default(),
    )?)
}

/// The system message's text: `chat_history[0]`,
pub(super) fn system_text(request: &CompletionRequest) -> Result<String> {
    let system = request
        .chat_history
        .first()
        .ok_or("chat_history non-empty")?;
    let Message::System { content } = &**system else {
        return Err(format!("expected Message::System first, got {system:?}").into());
    };
    Ok(content.clone())
}

/// The user prompt's text: the last `chat_history` message.
pub(super) fn prompt_text(request: &CompletionRequest) -> Result<String> {
    let prompt = request
        .chat_history
        .last()
        .ok_or("chat_history non-empty")?;
    let Message::User { content } = &**prompt else {
        return Err(format!("expected Message::User last, got {prompt:?}").into());
    };
    Ok(content
        .iter()
        .filter_map(|c| match c {
            UserContent::Text(t) => Some(t.text.clone()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" "))
}

/// Assert `needles` each occur in `haystack`, in this order.
pub(super) fn assert_in_order(haystack: &str, needles: &[&str]) -> Result<()> {
    let mut from = 0;
    for needle in needles {
        let at = haystack
            .get(from..)
            .and_then(|rest| rest.find(needle))
            .ok_or_else(|| format!("expected {needle:?} after byte {from} in:\n{haystack}"))?;
        from += at + needle.len();
    }
    Ok(())
}

/// The six pi sections, in pi's order.
pub(super) const SECTIONS: [&str; 9] = [
    "## Goal",
    "## Constraints & Preferences",
    "## Progress",
    "### Done",
    "### In Progress",
    "### Blocked",
    "## Key Decisions",
    "## Next Steps",
    "## Critical Context",
];

/// The rules both written templates carry verbatim.
pub(super) const FIDELITY_RULES: [&str; 4] = [
    "Quote error text, file paths, and identifiers exactly",
    "otherwise omit them",
    "Never invent content",
    "Do NOT start new work",
];

/// The two bracket clause forms every template carries: truncated tool or
/// thinking output, and older messages left out of the fitted input.
pub(super) const BRACKET_CLAUSES: [&str; 7] = [
    "A bracketed line announcing truncated tool or thinking output",
    "the call was made and its output is unavailable",
    "guess at what the output held",
    "A bracketed line announcing older messages left out",
    "those messages are gone from the input you are given",
    "neither a request nor an answer",
    "reconstruct them",
];

// endregion: --- Test Support
