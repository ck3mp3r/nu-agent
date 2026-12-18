//! The persisted lines that fold to their own row: a system notice and a
//! compaction summary.

use super::support::*;
use super::*;

use agnt_kernel::{CompactionSource, NoticeRecord};

// region:    --- Tests

/// A persisted system line folds to the system row it is; a transient warning and
/// a turn error are never persisted, so they fold to no row.
#[test]
fn test_transcript_fold_notice_is_a_system_row_only_for_a_system_kind() -> Result<()> {
    // -- Setup & Fixtures
    let log = [
        SessionRecord::Notice(NoticeRecord {
            kind: NoticeKind::System,
            text: "a system note".to_owned(),
        }),
        SessionRecord::Notice(NoticeRecord {
            kind: NoticeKind::Warning,
            text: "a transient warning".to_owned(),
        }),
        SessionRecord::Notice(NoticeRecord {
            kind: NoticeKind::TurnError,
            text: "the turn failed".to_owned(),
        }),
    ];

    // -- Exec
    let records = log.transcript_rows(SESSION);

    // -- Check
    let expected = vec![record(
        0,
        TranscriptRow::System {
            content: "a system note".to_owned(),
        },
    )];
    assert_eq!(records, expected, "one persisted line, one row");
    Ok(())
}

/// A completed compaction folds to the summary row it left in place of the region
/// it swept; a compaction that narrates no summary folds to no row.
#[test]
fn test_transcript_fold_completed_compaction_is_the_summary_row() -> Result<()> {
    // -- Setup & Fixtures
    let log = [
        SessionRecord::Compaction(CompactionRecord::Started {
            source: CompactionSource::Auto,
        }),
        SessionRecord::Compaction(CompactionRecord::Completed {
            source: Some(CompactionSource::Auto),
            summary: "the summary of what was swept".to_owned(),
        }),
        SessionRecord::Compaction(CompactionRecord::Failed {
            source: CompactionSource::Auto,
            message: "the sweep failed".to_owned(),
        }),
    ];

    // -- Exec
    let records = log.transcript_rows(SESSION);

    // -- Check
    let expected = vec![record(
        0,
        TranscriptRow::Compaction {
            content: "the summary of what was swept".to_owned(),
        },
    )];
    assert_eq!(
        records, expected,
        "only the completion is transcript content"
    );
    Ok(())
}

// endregion: --- Tests
