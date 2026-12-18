//! A prompt's row: the text the session accepted, and the footer facts its stamps
//! recorded.

use super::support::*;
use super::*;

use agnt_kernel::PromptStamps;

// region:    --- Tests

/// A prompt folds to the user's own text, carrying the footer facts its stamps
/// recorded.
#[test]
fn test_transcript_fold_prompt_is_the_user_row_with_its_stamp() -> Result<()> {
    // -- Setup & Fixtures
    let log = [SessionRecord::Prompt(PromptRecord {
        text: "what the user asked".to_owned(),
        stamps: PromptStamps {
            millis: Some(1_790_974_800_213),
            model: Some("anthropic/claude-sonnet-4-5".to_owned()),
            agent: Some("architect".to_owned()),
        },
        task_id: None,
    })];

    // -- Exec
    let records = log.transcript_rows(SESSION);

    // -- Check
    let expected = vec![record(
        0,
        TranscriptRow::User {
            content: "what the user asked".to_owned(),
            stamp: Some(TranscriptStamp {
                millis: 1_790_974_800_213,
                model: Some("anthropic/claude-sonnet-4-5".to_owned()),
                agent: Some("architect".to_owned()),
            }),
        },
    )];
    assert_eq!(records, expected, "one prompt SHALL fold to one user row");
    Ok(())
}

/// A prompt without a submit instant carries no stamp: a stamp identity with no
/// instant is a row this store never writes.
#[test]
fn test_transcript_fold_prompt_without_an_instant_carries_no_stamp() -> Result<()> {
    // -- Setup & Fixtures
    let log = [SessionRecord::Prompt(PromptRecord {
        text: "a replayed prompt".to_owned(),
        stamps: PromptStamps {
            millis: None,
            model: Some("anthropic/claude-sonnet-4-5".to_owned()),
            agent: None,
        },
        task_id: None,
    })];

    // -- Exec
    let records = log.transcript_rows(SESSION);

    // -- Check
    let stamps: Vec<Option<&TranscriptStamp>> = records
        .iter()
        .filter_map(|record| match record.row() {
            TranscriptRow::User { stamp, .. } => Some(stamp.as_ref()),
            _ => None,
        })
        .collect();
    assert_eq!(
        stamps,
        vec![None],
        "an identity with no instant SHALL fold to no stamp"
    );
    Ok(())
}

// endregion: --- Tests
