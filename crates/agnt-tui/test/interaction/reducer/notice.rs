use super::*;

use crate::state::StatusMessageKind;
use agnt_render::transcript::entry::NoticeEntry;
use agnt_render::transcript::ir::NoticeKind;
use agnt_runtime::protocol::events::{NoticeKind as RecordNotice, NoticeRecord};

// region:    --- Fixtures

/// The record a replayed log carries for a persisted notice.
fn notice_record(kind: RecordNotice, text: &str) -> SessionRecord {
    SessionRecord::Notice(NoticeRecord {
        kind,
        text: text.to_string(),
    })
}

/// Every notice row the transcript holds.
fn notice_rows(state: &AppState) -> Vec<&NoticeEntry> {
    state
        .transcript
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            TranscriptEntry::Notice(notice) => Some(notice),
            _ => None,
        })
        .collect()
}

// endregion: --- Fixtures

/// WHEN a warning narrates, THE footer SHALL carry it and THE transcript SHALL
/// gain no entry: a warning is transient state, never a row.
#[test]
fn test_interaction_reducer_notice_live_warning_sets_footer_without_a_row() -> Result<()> {
    // -- Setup & Fixtures
    let text = "compaction skipped: nothing to summarize";
    let mut state = AppState::default();
    let before = state.transcript.entries().len();

    // -- Exec
    let changed = reduce_narration(&mut state, system_message(RecordNotice::Warning, text));

    // -- Check: the footer marker is the whole effect.
    assert!(changed, "the footer marker is a change");
    assert_eq!(state.status.message.status_line(), text);
    assert_eq!(state.status.message.kind(), StatusMessageKind::Warning);

    // -- Check: the transcript is untouched — no row, live or otherwise.
    assert_eq!(
        state.transcript.entries().len(),
        before,
        "a footer warning places no transcript entry"
    );
    assert!(notice_rows(&state).is_empty(), "no notice row is painted");
    Ok(())
}

/// WHEN a persisted system line replays, THE transcript SHALL gain exactly one
/// system-lane notice row and THE footer SHALL stay untouched.
#[test]
fn test_interaction_reducer_notice_replayed_system_line_places_one_system_row() -> Result<()> {
    // -- Setup & Fixtures
    let text = "session resumed";
    let mut state = AppState::default();

    // -- Exec
    let changed = reduce_ui(&mut state, notice_record(RecordNotice::System, text));

    // -- Check: one row, of the drawer's one notice kind.
    assert!(changed, "a system line is transcript content");
    let rows = notice_rows(&state);
    assert_eq!(rows.len(), 1, "a system line places one row");
    let row = rows.first().ok_or("should have the system row")?;
    assert_eq!(row.kind, NoticeKind::System, "the row is a system notice");
    assert_eq!(row.text, text, "the row keeps the record's text");

    // -- Check: a replayed row is not a footer marker.
    assert!(
        state.status.message.status_line().is_empty(),
        "a replayed record sets no footer marker"
    );
    Ok(())
}

/// WHEN a warning record folds — the defensive path no producer feeds — THE fold
/// SHALL be a no-op: no row and no status change.
#[test]
fn test_interaction_reducer_notice_warning_record_is_a_no_op() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();

    // -- Exec
    let changed = reduce_ui(
        &mut state,
        notice_record(RecordNotice::Warning, "compaction skipped"),
    );

    // -- Check: nothing at all.
    assert!(!changed, "a warning record changes nothing");
    assert!(
        state.transcript.entries().is_empty(),
        "a warning record paints no row"
    );
    assert!(
        state.status.message.status_line().is_empty(),
        "a warning record sets no footer marker"
    );
    Ok(())
}

/// WHEN a TurnError folds from either channel, THE rows SHALL be equal and both
/// folds SHALL release the turn — the regression guard for the error path.
#[test]
fn test_interaction_reducer_notice_turn_error_folds_identically_both_lanes() -> Result<()> {
    // -- Setup & Fixtures
    let text = "the provider exploded";
    let mut live = AppState::default();
    let mut replayed = AppState::default();
    for state in [&mut live, &mut replayed] {
        state.phase = UiPhase::Busy;
        state.input_locked = true;
    }

    // -- Exec
    reduce_narration(&mut live, system_message(RecordNotice::TurnError, text));
    reduce_ui(&mut replayed, notice_record(RecordNotice::TurnError, text));

    // -- Check: the same system row, carrying the error prefix the path adds.
    let live_rows = notice_rows(&live);
    let replayed_rows = notice_rows(&replayed);
    assert_eq!(replayed_rows, live_rows, "the two folds produce one row");
    let row = live_rows.first().ok_or("should have the error row")?;
    assert_eq!(row.kind, NoticeKind::System, "a turn error is a system row");
    assert_eq!(row.text, format!("Error: {text}"));

    // -- Check: both folds release the turn they closed.
    for (label, state) in [("live", &live), ("replayed", &replayed)] {
        assert_eq!(state.phase, UiPhase::Idle, "{label}: the turn released");
        assert!(!state.input_locked, "{label}: the input unlocked");
    }
    Ok(())
}
