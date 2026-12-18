//! The turn boundary: which turn the rows that follow it belong to, and the row a
//! completion turn's trigger record occupies.

use super::support::*;
use super::*;

use agnt_kernel::TurnRecord;

// region:    --- Tests

/// The turn boundary attributes the rows that follow it: the log's rows belong to
/// the turn they were published under.
#[test]
fn test_transcript_fold_turn_boundary_attributes_the_rows() -> Result<()> {
    // -- Setup & Fixtures
    let log = [
        SessionRecord::Prompt(prompt("the first turn")),
        SessionRecord::Turn(TurnRecord::Completed { duration_ms: 12 }),
        SessionRecord::Prompt(prompt("the second turn")),
        SessionRecord::Turn(TurnRecord::Completed { duration_ms: 12 }),
    ];

    // -- Exec
    let records = log.transcript_rows(SESSION);

    // -- Check
    let turns: Vec<Option<i64>> = records.iter().map(TranscriptRecord::turn_seq).collect();
    assert_eq!(
        turns,
        vec![Some(1), Some(2)],
        "each row SHALL carry the turn it was published under"
    );
    Ok(())
}

/// A completion turn's trigger row is the record it carries, at the position its
/// turn occupies: the user position holds the peer task's identity.
#[test]
fn test_transcript_fold_a2a_task_is_the_trigger_row_of_its_turn() -> Result<()> {
    // -- Setup & Fixtures
    let log = [
        SessionRecord::Prompt(prompt("the first turn")),
        SessionRecord::Turn(TurnRecord::Completed { duration_ms: 12 }),
        SessionRecord::A2aTask(task_record()?),
        SessionRecord::Turn(TurnRecord::Completed { duration_ms: 12 }),
    ];

    // -- Exec
    let records = log.transcript_rows(SESSION);

    // -- Check
    let expected = vec![
        record(
            0,
            TranscriptRow::User {
                content: "the first turn".to_owned(),
                stamp: None,
            },
        )
        .with_turn_seq(Some(1)),
        record(
            1,
            TranscriptRow::User {
                content: "afa1fbf3-1111-2222-3333-444444444444".to_owned(),
                stamp: None,
            },
        )
        .with_turn_seq(Some(2)),
    ];
    assert_eq!(
        records, expected,
        "the completion turn occupies a user position carrying the record's identity"
    );
    Ok(())
}

// endregion: --- Tests
