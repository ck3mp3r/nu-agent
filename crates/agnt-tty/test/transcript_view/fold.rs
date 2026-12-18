//! The fold matrix, part one: the prose, the streamed answer, the reasoning rail,
//! and the boundaries that must never become rows.

use agnt_kernel::StopCause;
use agnt_render::transcript::entry::{ReasoningEntry, TranscriptEntry};
use agnt_render::transcript::ir::MessageRole;
use agnt_render::transcript::renderer::ItemStatus;

use super::support::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Messages

/// WHEN a prompt record folds, THEN the transcript carries one user row with the
/// prompt text and the stamps the accepting boundary knew.
#[test]
fn test_transcript_view_fold_prompt_is_the_user_row() -> Result<()> {
    // -- Setup & Fixtures
    let records = [prompt("hello there")];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    assert_eq!(entries.len(), 1, "one prompt is one row");
    let TranscriptEntry::Message(message) = &entries[0] else {
        return Err("the prompt row must be a message entry".into());
    };
    assert_eq!(message.role, MessageRole::User);
    assert_eq!(message.markdown, "hello there");
    assert_eq!(message.timestamp_millis, stamps().millis);
    assert_eq!(message.model, stamps().model);
    assert_eq!(message.agent, stamps().agent);
    Ok(())
}

// endregion: --- Messages

// region:    --- Answer

/// WHEN one call streams several deltas, THEN they fill one assistant block: the
/// block is keyed on the call, and each delta replaces its text in place.
#[test]
fn test_transcript_view_fold_chunks_fill_one_assistant_block() -> Result<()> {
    // -- Setup & Fixtures
    let call = inference();
    let records = [
        inference_started(call),
        inference_chunk(call, "The render"),
        inference_chunk(call, "The render loop plans"),
        inference_completed(),
    ];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    assert_eq!(entries.len(), 1, "one call is one streamed block");
    let TranscriptEntry::Message(message) = &entries[0] else {
        return Err("the streamed block must be a message entry".into());
    };
    assert_eq!(message.role, MessageRole::Assistant);
    assert_eq!(
        message.markdown, "The render loop plans",
        "the block carries the accumulated text, not the delta"
    );
    Ok(())
}

/// WHEN a second call streams, THEN its block is its own: the cursor follows the
/// call the chunk names.
#[test]
fn test_transcript_view_fold_second_call_opens_a_second_block() -> Result<()> {
    // -- Setup & Fixtures
    let first = inference();
    let second = inference();
    let records = [
        inference_chunk(first, "first answer"),
        inference_completed(),
        inference_started(second),
        inference_chunk(second, "second answer"),
    ];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let markdown: Vec<&str> = entries
        .iter()
        .filter_map(|entry| match entry {
            TranscriptEntry::Message(message) => Some(message.markdown.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(markdown, vec!["first answer", "second answer"]);
    Ok(())
}

/// WHEN a stop carries a reason, THEN the reason is an assistant row: the
/// content the turn ended with is transcript content.
#[test]
fn test_transcript_view_fold_stop_reports_its_reason_as_a_row() -> Result<()> {
    // -- Setup & Fixtures
    let records = [stopped(StopCause::DoomLoop, "the loop guard stopped it")];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    assert_eq!(entries.len(), 1);
    let TranscriptEntry::Message(message) = &entries[0] else {
        return Err("the stop reason must be a message entry".into());
    };
    assert_eq!(message.role, MessageRole::Assistant);
    assert_eq!(message.markdown, "the loop guard stopped it");
    Ok(())
}

/// WHEN the user cancelled, THEN no row is added: the notice is the surface's own
/// status line, and this surface has none.
#[test]
fn test_transcript_view_fold_user_cancel_adds_no_row() -> Result<()> {
    // -- Setup & Fixtures
    let call = inference();
    let records = [
        inference_chunk(call, "partial answer"),
        stopped(StopCause::UserCancelled, "cancelled by the user"),
    ];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    assert_eq!(
        fold.manager().entries().count(),
        1,
        "the streamed block is kept and the cancel paints nothing"
    );
    Ok(())
}

// endregion: --- Answer

// region:    --- Reasoning

/// WHEN a call streams reasoning and settles, THEN its rail is one entry: the
/// chunks fill it and the settle morphs it in place.
#[test]
fn test_transcript_view_fold_reasoning_is_one_rail_morphed_by_its_settle() -> Result<()> {
    // -- Setup & Fixtures
    let call = inference();
    let records = [
        reasoning_chunk(call, "weighing"),
        reasoning_chunk(call, "weighing the options"),
        reasoning_settled(call, Some("the settled reasoning"), false, Some(1_200)),
    ];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    assert_eq!(entries.len(), 1, "one call is one rail");
    let TranscriptEntry::Reasoning(rail) = &entries[0] else {
        return Err("the rail must be a reasoning entry".into());
    };
    let expected = ReasoningEntry {
        status: ItemStatus::Done,
        thinking: Some("the settled reasoning".to_string()),
        redacted: false,
        elapsed_millis: Some(1_200),
    };
    assert_eq!(*rail, expected);
    Ok(())
}

/// WHEN a call completes without a settle, THEN its rail stops spinning: the
/// content carried no reasoning block.
#[test]
fn test_transcript_view_fold_completion_stops_a_rail_without_a_settle() -> Result<()> {
    // -- Setup & Fixtures
    let call = inference();
    let records = [reasoning_chunk(call, "thinking"), inference_completed()];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let Some(TranscriptEntry::Reasoning(rail)) = entries.first() else {
        return Err("the rail must be a reasoning entry".into());
    };
    assert_eq!(
        rail.status,
        ItemStatus::Done,
        "the rail stops on completion"
    );
    Ok(())
}

/// WHEN a redacted block settles without a delta, THEN its rail is pushed
/// already settled, carrying the withheld placeholder.
#[test]
fn test_transcript_view_fold_redacted_reasoning_pushes_its_settled_rail() -> Result<()> {
    // -- Setup & Fixtures
    let call = inference();
    let records = [reasoning_settled(call, None, true, None)];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    assert_eq!(entries.len(), 1, "a settle with no rail pushes one");
    let TranscriptEntry::Reasoning(rail) = &entries[0] else {
        return Err("the rail must be a reasoning entry".into());
    };
    assert_eq!(rail.status, ItemStatus::Done);
    assert_eq!(rail.summary(), "thinking withheld");
    Ok(())
}

// endregion: --- Reasoning

// region:    --- Boundaries

/// WHEN the session and turn boundaries fold, THEN they add no row: this
/// transcript holds the one turn it was handed.
#[test]
fn test_transcript_view_fold_boundaries_are_not_rows() -> Result<()> {
    // -- Setup & Fixtures
    let records = [session_started(), prompt("hi"), turn_completed()];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    assert_eq!(
        fold.manager().entries().count(),
        1,
        "only the prompt is a row; the boundaries are bookkeeping"
    );
    Ok(())
}

/// WHEN notices fold, THEN a system line and a turn error are rows and a warning
/// is not: a warning is footer state.
#[test]
fn test_transcript_view_fold_notices_are_system_rows() -> Result<()> {
    // -- Setup & Fixtures
    let records = [
        notice(agnt_kernel::NoticeKind::System, "compaction skipped"),
        notice(agnt_kernel::NoticeKind::TurnError, "the provider refused"),
        notice(agnt_kernel::NoticeKind::Warning, "a footer warning"),
    ];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let texts: Vec<&str> = entries
        .iter()
        .filter_map(|entry| match entry {
            TranscriptEntry::Notice(notice) => Some(notice.text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        texts,
        vec!["compaction skipped", "Error: the provider refused"],
        "the warning never becomes a transcript row"
    );
    Ok(())
}

// endregion: --- Boundaries
