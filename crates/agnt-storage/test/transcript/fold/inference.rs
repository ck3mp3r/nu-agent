//! One inference call's rows: the answer text its deltas accumulate, and the
//! reasoning block it settled.

use super::support::*;
use super::*;

// region:    --- Tests

/// One completion call's framing — its start, its deltas, its completion — folds
/// to the one answer row the call is, carrying the text the call accumulated.
#[test]
fn test_transcript_fold_inference_chunks_fold_to_one_answer() -> Result<()> {
    // -- Setup & Fixtures
    let inference = InferenceId::mint();
    let log = [
        SessionRecord::Inference(InferenceRecord::Started { inference }),
        SessionRecord::Inference(InferenceRecord::Chunk {
            inference,
            delta: "the model's ".to_owned(),
            aggregated: "the model's ".to_owned(),
        }),
        SessionRecord::Inference(InferenceRecord::Chunk {
            inference,
            delta: "answer".to_owned(),
            aggregated: "the model's answer".to_owned(),
        }),
        SessionRecord::Inference(InferenceRecord::Completed { usage: usage() }),
    ];

    // -- Exec
    let records = log.transcript_rows(SESSION);

    // -- Check
    let expected = vec![record(
        0,
        TranscriptRow::Assistant {
            content: "the model's answer".to_owned(),
        },
    )];
    assert_eq!(
        records, expected,
        "one call SHALL fold to one answer row, never one row per delta"
    );
    Ok(())
}

/// A settled reasoning block folds to the reasoning row it is: its text, or a
/// redacted block with none.
#[test]
fn test_transcript_fold_reasoning_settled_is_the_reasoning_row() -> Result<()> {
    // -- Setup & Fixtures
    let shown = InferenceId::mint();
    let withheld = InferenceId::mint();
    let log = [
        SessionRecord::Inference(InferenceRecord::Started { inference: shown }),
        SessionRecord::Inference(InferenceRecord::ReasoningSettled {
            inference: shown,
            thinking: Some("the model's reasoning".to_owned()),
            redacted: false,
            elapsed_millis: Some(1_200),
        }),
        SessionRecord::Inference(InferenceRecord::Started {
            inference: withheld,
        }),
        SessionRecord::Inference(InferenceRecord::ReasoningSettled {
            inference: withheld,
            thinking: None,
            redacted: true,
            elapsed_millis: None,
        }),
    ];

    // -- Exec
    let records = log.transcript_rows(SESSION);

    // -- Check
    let expected = vec![
        record(
            0,
            TranscriptRow::Reasoning {
                text: "the model's reasoning".to_owned(),
                redacted: false,
            },
        ),
        record(
            1,
            TranscriptRow::Reasoning {
                text: String::new(),
                redacted: true,
            },
        ),
    ];
    assert_eq!(
        records, expected,
        "a withheld block SHALL keep its flag and no text"
    );
    Ok(())
}

// endregion: --- Tests
