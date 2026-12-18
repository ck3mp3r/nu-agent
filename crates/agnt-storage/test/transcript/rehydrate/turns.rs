//! The projection's turn shape: where a turn ends, which turn a completion
//! record belongs to, and the round trip back through the fold.

use super::support::*;
use super::*;

use crate::transcript::TranscriptFold;

// region:    --- Tests

/// The rows of another turn end the turn the rows before them hold, and the rows
/// have written no boundary of their own: the log closes the turn it left open.
#[test]
fn test_transcript_rehydrate_turns_follow_the_rows() -> Result<()> {
    // -- Setup & Fixtures: two turns, the second opened by the third row
    let rows = vec![
        record(
            0,
            TranscriptRow::User {
                content: "q1".to_owned(),
                stamp: None,
            },
        ),
        record(
            1,
            TranscriptRow::Assistant {
                content: "a1".to_owned(),
            },
        ),
        record(
            2,
            TranscriptRow::User {
                content: "q2".to_owned(),
                stamp: None,
            },
        )
        .with_turn_seq(Some(2)),
    ];

    // -- Exec
    let log = rows.as_slice().record_log(&HashMap::new());

    // -- Check
    assert_eq!(
        log_kinds(&log),
        vec![
            "prompt",
            "started",
            "chunk",
            "completed",
            "turn",
            "prompt",
            "turn"
        ],
        "a turn ends where the next one's rows start, and the last turn closes: {log:?}"
    );
    Ok(())
}

/// A completion turn's user row is the record the turn carried, never the row's
/// own text — one turn, one record.
#[test]
fn test_transcript_rehydrate_a2a_turn_is_its_record() -> Result<()> {
    // -- Setup & Fixtures: a completion turn's row, and the record its turn holds
    let completion = task_record()?;
    let rows = vec![
        record(
            0,
            TranscriptRow::User {
                content: completion.task.id.clone(),
                stamp: None,
            },
        ),
        record(
            1,
            TranscriptRow::Assistant {
                content: "the reply".to_owned(),
            },
        ),
    ];
    let completions = HashMap::from([(1, completion.clone())]);

    // -- Exec
    let log = rows.as_slice().record_log(&completions);

    // -- Check
    assert_eq!(
        log.first(),
        Some(&SessionRecord::A2aTask(completion.clone())),
        "the row sits where its turn does: {log:?}"
    );
    assert!(
        !log.iter().any(|record| matches!(
            record,
            SessionRecord::Prompt(prompt) if prompt.text == completion.task.id
        )),
        "the completion turn paints no prompt: {log:?}"
    );
    Ok(())
}

/// A fold projected back and folded again is the same transcript: the two
/// directions are one round trip over every block kind a row carries.
#[test]
fn test_transcript_rehydrate_round_trips_the_fold() -> Result<()> {
    // -- Setup & Fixtures: a log carrying every block kind, over three turns
    let log = every_block_log()?;
    let folded = log.as_slice().transcript_rows(SESSION);
    let completions = HashMap::from([(2, task_record()?)]);

    // -- Exec
    let projected = folded.as_slice().record_log(&completions);
    let refolded = projected.as_slice().transcript_rows(SESSION);

    // -- Check
    assert_eq!(
        refolded, folded,
        "the rows SHALL be the fold of their own projection"
    );
    Ok(())
}

// endregion: --- Tests
