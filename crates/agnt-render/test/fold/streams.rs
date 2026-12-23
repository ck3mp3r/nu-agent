//! The streaming rows: an answer block a burst rewrites, the reasoning rail a
//! settle morphs or pushes, and the rail a stop closes.

use super::support::*;

use crate::transcript::entry::TranscriptEntry;
use crate::transcript::renderer::ItemStatus;
use agnt_kernel::{InferenceId, InferenceRecord, SessionRecord, StopCause};

/// WHEN a call streams two deltas, THEN the list SHALL hold one block holding the
/// last aggregate, and its boundary SHALL extend its last row alone.
#[test]
fn test_fold_answer_block_is_one_entry_a_burst_rewrites() -> Result<()> {
    // -- Setup & Fixtures
    let inference = InferenceId::mint();
    let records = [chunk(inference, "a"), chunk(inference, "a b")];

    // -- Exec
    let (fold, list) = fold_records(&records);

    // -- Check
    let [TranscriptEntry::Message(message)] = list.entries.as_slice() else {
        return Err("one message entry".into());
    };
    assert_eq!(message.markdown, "a b");
    assert_eq!(fold.frontier(), Some(0));
    assert!(fold.streams_last_row(&list, 0));
    Ok(())
}

/// WHEN a reasoning settle lands on the rail a chunk opened, THEN the rail SHALL
/// morph in place: one entry, `Done`, carrying the settled text.
#[test]
fn test_fold_reasoning_settle_morphs_the_open_rail() -> Result<()> {
    // -- Setup & Fixtures
    let inference = InferenceId::mint();
    let records = [
        SessionRecord::Inference(InferenceRecord::ReasoningChunk {
            inference,
            delta: "think".to_string(),
            aggregated: "think".to_string(),
        }),
        SessionRecord::Inference(InferenceRecord::ReasoningSettled {
            inference,
            thinking: Some("think".to_string()),
            redacted: false,
            elapsed_millis: Some(5),
        }),
    ];

    // -- Exec
    let (fold, list) = fold_records(&records);

    // -- Check
    let [TranscriptEntry::Reasoning(rail)] = list.entries.as_slice() else {
        return Err("one rail entry".into());
    };
    assert_eq!(rail.status, ItemStatus::Done);
    assert_eq!(rail.thinking.as_deref(), Some("think"));
    assert_eq!(rail.elapsed_millis, Some(5));
    assert_eq!(fold.frontier(), None);
    Ok(())
}

/// WHEN a settle names a call that streamed no delta, THEN the settled rail SHALL
/// be pushed: a withheld block has no rail to morph.
#[test]
fn test_fold_redacted_settle_pushes_the_rail() -> Result<()> {
    // -- Setup & Fixtures
    let records = [SessionRecord::Inference(
        InferenceRecord::ReasoningSettled {
            inference: InferenceId::mint(),
            thinking: None,
            redacted: true,
            elapsed_millis: None,
        },
    )];

    // -- Exec
    let (_fold, list) = fold_records(&records);

    // -- Check
    let [TranscriptEntry::Reasoning(rail)] = list.entries.as_slice() else {
        return Err("one rail entry".into());
    };
    assert!(rail.redacted);
    Ok(())
}

/// WHEN a call stopped before it settled, THEN its rail SHALL close as
/// `Cancelled`, and a user cancel SHALL add no row.
#[test]
fn test_fold_stopped_call_closes_the_rail_without_a_cancel_row() -> Result<()> {
    // -- Setup & Fixtures
    let inference = InferenceId::mint();
    let records = [
        SessionRecord::Inference(InferenceRecord::ReasoningChunk {
            inference,
            delta: "think".to_string(),
            aggregated: "think".to_string(),
        }),
        SessionRecord::Inference(InferenceRecord::Stopped {
            cause: StopCause::UserCancelled,
            reason: "stopped".to_string(),
        }),
    ];

    // -- Exec
    let (_fold, list) = fold_records(&records);

    // -- Check
    let [TranscriptEntry::Reasoning(rail)] = list.entries.as_slice() else {
        return Err("the rail alone".into());
    };
    assert_eq!(rail.status, ItemStatus::Cancelled);
    Ok(())
}
