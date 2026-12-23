//! The notice and compaction rows: what a record of each kind writes, and nothing
//! more.

use super::support::*;

use crate::transcript::entry::{TaskEntry, TranscriptEntry};
use crate::transcript::renderer::ItemStatus;
use agnt_kernel::{
    CompactionRecord, CompactionSource, NoticeKind, NoticeRecord, SessionRecord, SummaryStage,
};

/// WHEN a notice record folds, THEN its kind SHALL decide the row: a system line
/// as written, a turn error with the fold's prefix, and a warning no row at all.
#[test]
fn test_fold_notice_kinds_decide_the_row() -> Result<()> {
    // -- Setup & Fixtures
    let records = [
        SessionRecord::Notice(NoticeRecord {
            kind: NoticeKind::System,
            text: "system".to_string(),
        }),
        SessionRecord::Notice(NoticeRecord {
            kind: NoticeKind::TurnError,
            text: "boom".to_string(),
        }),
        SessionRecord::Notice(NoticeRecord {
            kind: NoticeKind::Warning,
            text: "warned".to_string(),
        }),
    ];

    // -- Exec
    let (_fold, list) = fold_records(&records);

    // -- Check
    let texts: Vec<&str> = list
        .entries
        .iter()
        .filter_map(|entry| match entry {
            TranscriptEntry::Notice(notice) => Some(notice.text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, vec!["system", "Error: boom"]);
    Ok(())
}

/// WHEN a compaction streams and then completes, THEN its two rows SHALL be the
/// call line and the canonical summary, and the streamed block SHALL be gone.
#[test]
fn test_fold_compaction_streams_then_replaces_its_summary() -> Result<()> {
    // -- Setup & Fixtures
    let records = [
        SessionRecord::Compaction(CompactionRecord::Started {
            source: CompactionSource::Auto,
        }),
        SessionRecord::Compaction(CompactionRecord::SummaryChunk {
            source: CompactionSource::Auto,
            stage: SummaryStage::History,
            delta: "part".to_string(),
            aggregated: "part".to_string(),
        }),
        SessionRecord::Compaction(CompactionRecord::Completed {
            source: Some(CompactionSource::Auto),
            summary: "the swept context".to_string(),
        }),
    ];

    // -- Exec
    let (_fold, list) = fold_records(&records);

    // -- Check
    let [
        TranscriptEntry::Task(task),
        TranscriptEntry::Message(message),
    ] = list.entries.as_slice()
    else {
        return Err("the call line and the canonical summary".into());
    };
    let TaskEntry {
        name,
        summary,
        status,
    } = task;
    assert_eq!(name, "Compaction");
    assert_eq!(summary, "auto");
    assert_eq!(*status, ItemStatus::Done);
    assert_eq!(message.markdown, "the swept context");
    Ok(())
}
