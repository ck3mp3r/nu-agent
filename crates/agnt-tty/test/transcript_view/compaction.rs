//! The fold matrix, part three: the compaction block and its summary.

use agnt_kernel::{CompactionSource, SummaryStage};
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::ir::NoticeKind;
use agnt_render::transcript::renderer::ItemStatus;

use crate::transcript_view::TranscriptFold;

use super::support::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Compaction

/// WHEN a sweep streams and completes, THEN its call line settles in place and
/// the completion's merged summary replaces the provisional streamed block.
#[test]
fn test_transcript_view_fold_compaction_replaces_its_streamed_block() -> Result<()> {
    // -- Setup & Fixtures
    let records = [
        compaction_started(CompactionSource::Auto),
        summary_chunk(CompactionSource::Auto, SummaryStage::History, "first pass"),
        summary_chunk(
            CompactionSource::Auto,
            SummaryStage::History,
            "first pass, second pass",
        ),
        compaction_completed(Some(CompactionSource::Auto), "the final summary"),
    ];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    assert_eq!(entries.len(), 2, "one call line and one summary row");
    let TranscriptEntry::Task(task) = &entries[0] else {
        return Err("the sweep must open a task line".into());
    };
    assert_eq!(task.name, "Compaction");
    assert_eq!(task.summary, "auto");
    assert_eq!(task.status, ItemStatus::Done);
    let TranscriptEntry::Message(summary) = &entries[1] else {
        return Err("the summary must be a message entry".into());
    };
    assert_eq!(
        summary.markdown, "the final summary",
        "the streamed text was provisional"
    );
    Ok(())
}

/// WHEN the turn-prefix pass streams, THEN it paints nothing mid-flight: its
/// text reaches the block through the merged summary.
#[test]
fn test_transcript_view_fold_turn_prefix_chunk_paints_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let records = [
        compaction_started(CompactionSource::Auto),
        summary_chunk(
            CompactionSource::Auto,
            SummaryStage::TurnPrefix,
            "the earlier part of the turn",
        ),
    ];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    assert_eq!(entries.len(), 1, "only the call line is painted");
    assert!(
        matches!(entries[0], TranscriptEntry::Task(_)),
        "the call line is the one row: {entries:?}"
    );
    Ok(())
}

/// WHEN a sweep fails, THEN its line closes as failed and one notice says why.
#[test]
fn test_transcript_view_fold_compaction_failure_is_reported() -> Result<()> {
    // -- Setup & Fixtures
    let records = [
        compaction_started(CompactionSource::Manual),
        compaction_failed(CompactionSource::Manual, "the model refused"),
    ];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let Some(TranscriptEntry::Task(task)) = entries.first() else {
        return Err("the sweep must open a task line".into());
    };
    assert_eq!(task.status, ItemStatus::Failed);
    assert_eq!(
        task.summary, "slash",
        "the manual source reads as the drawer's word"
    );
    let Some(TranscriptEntry::Notice(notice)) = entries.get(1) else {
        return Err("the failure must be reported".into());
    };
    assert_eq!(notice.kind, NoticeKind::System);
    assert_eq!(
        notice.text,
        "Compaction failed deterministically: the model refused"
    );
    Ok(())
}

/// WHEN the newest compaction is undone, THEN a notice says the restored
/// messages are the context the next turn runs on.
#[test]
fn test_transcript_view_fold_uncompacted_is_reported() -> Result<()> {
    // -- Setup & Fixtures
    let records = [
        compaction_started(CompactionSource::Auto),
        compaction_completed(Some(CompactionSource::Auto), "a summary"),
        uncompacted(CompactionSource::Auto),
    ];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let last = entries.last().ok_or("the undo notice")?;
    let TranscriptEntry::Notice(notice) = last else {
        return Err("the undo must be reported as a notice".into());
    };
    assert_eq!(
        notice.text,
        "Compaction undone: the restored messages are the context the next turn runs on"
    );
    Ok(())
}

/// WHEN a replayed completion names no source, THEN the drawer labels that row
/// itself: the store keeps the summary, not where the sweep came from.
#[test]
fn test_transcript_view_fold_replayed_completion_is_labelled_history() -> Result<()> {
    // -- Setup & Fixtures
    let records = [compaction_completed(None, "a replayed summary")];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let Some(TranscriptEntry::Task(task)) = entries.first() else {
        return Err("the replayed sweep must open a task line".into());
    };
    assert_eq!(task.summary, "history");
    assert_eq!(task.status, ItemStatus::Done);
    Ok(())
}

/// WHEN a sweep streams a summary wrapped in one fenced block, THEN its prose row
/// carries the unwrapped text, and the completion's fenced summary likewise.
#[test]
fn test_transcript_view_fold_compaction_unwraps_a_fenced_summary() -> Result<()> {
    // -- Setup & Fixtures
    let mut fold = TranscriptFold::default();
    fold.fold(&compaction_started(CompactionSource::Auto));
    fold.fold(&summary_chunk(
        CompactionSource::Auto,
        SummaryStage::History,
        "```text\nthe streamed summary\n```",
    ));

    // -- Exec & Check
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let Some(TranscriptEntry::Message(summary)) = entries.get(1) else {
        return Err("the streamed summary must be a message entry".into());
    };
    assert_eq!(
        summary.markdown, "the streamed summary",
        "the echoed fence is not the row"
    );

    fold.fold(&compaction_completed(
        Some(CompactionSource::Auto),
        "```\nthe final summary\n```",
    ));
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let Some(TranscriptEntry::Message(summary)) = entries.get(1) else {
        return Err("the completion's summary must be a message entry".into());
    };
    assert_eq!(summary.markdown, "the final summary");
    Ok(())
}

/// WHEN a whitespace-only summary chunk streams before any text, THEN no block
/// opens: the first real chunk is the one that opens it.
#[test]
fn test_transcript_view_fold_blank_summary_chunk_opens_no_block() -> Result<()> {
    // -- Setup & Fixtures
    let mut fold = TranscriptFold::default();
    fold.fold(&compaction_started(CompactionSource::Auto));

    // -- Exec & Check
    for blank in ["", "  ", "\n"] {
        fold.fold(&summary_chunk(
            CompactionSource::Auto,
            SummaryStage::History,
            blank,
        ));
        let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
        assert_eq!(entries.len(), 1, "the blank chunk {blank:?} opened a row");
        assert!(matches!(entries[0], TranscriptEntry::Task(_)));
    }

    fold.fold(&summary_chunk(
        CompactionSource::Auto,
        SummaryStage::History,
        "the streamed summary",
    ));
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    assert_eq!(entries.len(), 2, "the real chunk opens the block");
    let Some(TranscriptEntry::Message(summary)) = entries.get(1) else {
        return Err("the streamed summary must be a message entry".into());
    };
    assert_eq!(summary.markdown, "the streamed summary");
    Ok(())
}

// endregion: --- Compaction
