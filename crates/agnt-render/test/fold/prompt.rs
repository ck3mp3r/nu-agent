//! The user-side rows: a prompt, a peer task's completion, and the boundaries
//! that add no row of their own.

use super::support::*;

use crate::transcript::entry::TranscriptEntry;
use crate::transcript::fold::{NoDoor, TranscriptFold};
use crate::transcript::ir::MessageRole;
use agnt_kernel::{SessionRecord, TurnRecord};

/// WHEN a prompt folds, THEN the list SHALL hold one user row carrying the
/// record's stamps verbatim.
#[test]
fn test_fold_prompt_is_one_user_row_with_its_stamps() -> Result<()> {
    // -- Exec
    let (_fold, list) = fold_records(&[prompt("hello")]);

    // -- Check
    let [TranscriptEntry::Message(message)] = list.entries.as_slice() else {
        return Err("one message entry".into());
    };
    assert_eq!(message.role, MessageRole::User);
    assert_eq!(message.markdown, "hello");
    assert_eq!(message.timestamp_millis, Some(7));
    assert_eq!(message.model.as_deref(), Some("m"));
    assert_eq!(message.agent.as_deref(), Some("a"));
    Ok(())
}

/// WHEN a peer task reaches a terminal state, THEN the list SHALL hold one user
/// row whose stamp is the instant the surface folded it.
#[test]
fn test_fold_a2a_completion_is_one_user_row_stamped_by_the_surface() -> Result<()> {
    // -- Exec
    let (_fold, list) = fold_records(&[a2a_completion()]);

    // -- Check
    let [TranscriptEntry::Message(message)] = list.entries.as_slice() else {
        return Err("one message entry".into());
    };
    assert_eq!(message.role, MessageRole::User);
    assert!(
        message.markdown.contains("COMPLETED"),
        "{}",
        message.markdown
    );
    assert_eq!(message.timestamp_millis, Some(1_000));
    Ok(())
}

/// WHEN the list already holds the record, THEN the fold SHALL write nothing.
#[test]
fn test_fold_unclaimed_record_writes_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let mut fold = TranscriptFold::default();
    let mut list = TestList {
        refuse: 1,
        ..TestList::default()
    };

    // -- Exec
    let report = fold.apply(&mut list, &prompt("hello"), &NoDoor, None);

    // -- Check
    assert!(!report.changed);
    assert!(list.entries.is_empty());
    Ok(())
}

/// WHEN a session or turn boundary folds, THEN it SHALL write no row: those are
/// the surface's bookkeeping.
#[test]
fn test_fold_turn_boundary_writes_no_row() -> Result<()> {
    // -- Exec
    let (_fold, list) = fold_records(&[SessionRecord::Turn(TurnRecord::Completed {
        duration_ms: 1,
    })]);

    // -- Check
    assert!(list.entries.is_empty());
    Ok(())
}
