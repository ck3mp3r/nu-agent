//! The fold's own ordering: the positions it numbers, and the session every row
//! belongs to.

use super::support::*;
use super::*;

use agnt_kernel::NoticeRecord;

// region:    --- Tests

/// The rows are the session's, and their positions are the fold's own order.
#[test]
fn test_transcript_fold_positions_follow_the_fold_order() -> Result<()> {
    // -- Setup & Fixtures
    let inference = InferenceId::mint();
    let log = [
        SessionRecord::Prompt(prompt("q1")),
        SessionRecord::Inference(InferenceRecord::Started { inference }),
        SessionRecord::Inference(InferenceRecord::Chunk {
            inference,
            delta: "a1".to_owned(),
            aggregated: "a1".to_owned(),
        }),
        SessionRecord::Notice(NoticeRecord {
            kind: NoticeKind::System,
            text: "a note".to_owned(),
        }),
    ];

    // -- Exec
    let records = log.transcript_rows(SESSION);

    // -- Check
    let positions: Vec<i64> = records.iter().map(TranscriptRecord::row_seq).collect();
    assert_eq!(
        positions,
        vec![0, 1, 2],
        "the fold SHALL number its own order"
    );
    let kinds: Vec<&str> = records
        .iter()
        .map(|record| match record.row() {
            TranscriptRow::User { .. } => "user",
            TranscriptRow::Assistant { .. } => "assistant",
            TranscriptRow::System { .. } => "system",
            other => other.kind(),
        })
        .collect();
    assert_eq!(kinds, vec!["user", "assistant", "system"]);
    for record in &records {
        assert_eq!(
            record.session(),
            SESSION,
            "every row SHALL be the session's"
        );
    }
    Ok(())
}

// endregion: --- Tests
