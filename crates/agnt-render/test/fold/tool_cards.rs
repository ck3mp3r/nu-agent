//! The gate-beat card cases: when a card lands on its call's row, in every order the
//! two lanes can publish it in.
//!
//! The gate lane and the stream lane publish independently, so a beat can reach the
//! fold ahead of its call's `Started` record, between its start and its settle, or
//! after the call has settled. All three orders paint the one row the call owns.

use super::support::*;

use crate::transcript::entry::TranscriptEntry;
use crate::transcript::fold::{NoDoor, TranscriptFold};
use crate::transcript::renderer::ItemStatus;
use agnt_kernel::{
    AutoResolution, PermissionRecord, SessionRecord, ToolCall, ToolOutcome, ToolRecord,
};

/// The policy-allowed beat the resolver publishes before a gate settles.
fn auto_resolved(call: &ToolCall, shows_preview: bool, preview: Option<&str>) -> SessionRecord {
    SessionRecord::Permission(PermissionRecord::AutoResolved {
        rule_identity: "tool:nu".to_string(),
        action: AutoResolution::Allow,
        reason: None,
        call_id: Some(call.id().clone()),
        shows_preview,
        preview: preview.map(str::to_string),
    })
}

/// WHEN a gate beat folds after its call has settled, THEN the settled row SHALL keep
/// its status and gain the beat's card.
#[test]
fn fold_tool_card_beat_after_settle_lands_the_card() -> Result<()> {
    // -- Setup & Fixtures
    let call = nu_call();
    let records = [
        SessionRecord::Tool(ToolRecord::Started { call: call.clone() }),
        SessionRecord::Tool(ToolRecord::Completed {
            call: call.clone(),
            outcome: ToolOutcome::Success {
                text: "done".to_string(),
            },
            elapsed_millis: Some(9),
        }),
        auto_resolved(&call, true, Some("ls | sort")),
    ];

    // -- Exec
    let (_fold, list) = fold_records(&records);

    // -- Check
    let [TranscriptEntry::Tool(tool)] = list.entries.as_slice() else {
        return Err("exactly one tool entry".into());
    };
    assert_eq!(tool.status, ItemStatus::Done, "the settle keeps its status");
    assert!(
        tool.preview.is_some(),
        "the beat's content is the card, landed after the settle"
    );
    Ok(())
}

/// WHEN a gate beat that carries no content folds after its call has settled, THEN the
/// producer's none SHALL outrank the door's card, and the row's status SHALL stay the
/// settle's.
#[test]
fn fold_tool_card_beat_after_settle_without_content_clears_the_door_card() -> Result<()> {
    // -- Setup & Fixtures
    let call = nu_call();
    let mut fold = TranscriptFold::default();
    let mut list = TestList::default();
    let started = SessionRecord::Tool(ToolRecord::Started { call: call.clone() });
    let completed = SessionRecord::Tool(ToolRecord::Completed {
        call: call.clone(),
        outcome: ToolOutcome::Success {
            text: "done".to_string(),
        },
        elapsed_millis: None,
    });

    // -- Exec
    fold.apply(&mut list, &started, &TestDoor("ls | sort"), None);
    fold.apply(&mut list, &completed, &NoDoor, None);
    let door_carded = matches!(
        list.entries.as_slice(),
        [TranscriptEntry::Tool(tool)] if tool.preview.is_some()
    );
    fold.apply(&mut list, &auto_resolved(&call, true, None), &NoDoor, None);

    // -- Check
    assert!(door_carded, "the door cards a call no beat answered");
    let [TranscriptEntry::Tool(tool)] = list.entries.as_slice() else {
        return Err("exactly one tool entry".into());
    };
    assert_eq!(tool.status, ItemStatus::Done);
    assert!(
        tool.preview.is_none(),
        "the beat's absence outranks the door on a settled row too"
    );
    Ok(())
}

/// WHEN a gate beat folds ahead of its call's `Started` record, THEN it SHALL be held
/// and land its card when that call starts, and a beat nothing follows SHALL add no
/// row of its own.
#[test]
fn fold_tool_card_beat_ahead_of_its_call_is_held_until_the_call_starts() -> Result<()> {
    // -- Setup & Fixtures
    let call = nu_call();
    let held = auto_resolved(&call, true, Some("ls | sort"));
    let started = SessionRecord::Tool(ToolRecord::Started { call: call.clone() });
    let completed = SessionRecord::Tool(ToolRecord::Completed {
        call,
        outcome: ToolOutcome::Success {
            text: "done".to_string(),
        },
        elapsed_millis: None,
    });

    // -- Exec: the beat alone opens no row, and the call's own records then land it.
    let (_before, alone) = fold_records(std::slice::from_ref(&held));
    let (_after, list) = fold_records(&[held, started, completed]);

    // -- Check
    assert!(
        alone.entries.is_empty(),
        "a beat for a call the fold never saw adds no row"
    );
    let [TranscriptEntry::Tool(tool)] = list.entries.as_slice() else {
        return Err("exactly one tool entry".into());
    };
    assert_eq!(tool.status, ItemStatus::Done);
    assert!(
        tool.preview.is_some(),
        "the held card lands when the call starts"
    );
    Ok(())
}

/// WHEN a gate beat folds between two identical calls, THEN it SHALL paint the
/// settled twin and stay held for the call that starts next, so both entries
/// carry the card.
#[test]
fn test_fold_tool_card_requested_beat_before_a_repeated_started_cards_both_entries() -> Result<()> {
    // -- Setup & Fixtures: two identical calls share one id, and the beat folds
    // between them, while the map still names the settled first entry.
    let call = nu_call();
    let started = SessionRecord::Tool(ToolRecord::Started { call: call.clone() });
    let completed = SessionRecord::Tool(ToolRecord::Completed {
        call: call.clone(),
        outcome: ToolOutcome::Success {
            text: "done".to_string(),
        },
        elapsed_millis: Some(9),
    });
    let records = [
        started.clone(),
        completed.clone(),
        beat(call.clone(), true, Some("ls | sort")),
        started,
        completed,
    ];

    // -- Exec
    let (_fold, list) = fold_records(&records);

    // -- Check
    let [TranscriptEntry::Tool(first), TranscriptEntry::Tool(second)] = list.entries.as_slice()
    else {
        return Err("exactly two tool entries".into());
    };
    assert!(first.preview.is_some(), "the beat paints the settled twin");
    assert!(
        second.preview.is_some(),
        "the held card lands on the call that starts next"
    );
    Ok(())
}

/// WHEN an auto-resolved beat folds between two identical calls, THEN it SHALL
/// paint the settled twin and stay held for the call that starts next, so both
/// entries carry the card.
#[test]
fn test_fold_tool_card_auto_resolved_beat_before_a_repeated_started_cards_both_entries()
-> Result<()> {
    // -- Setup & Fixtures: the policy record carries the same id the settled
    // entry answers to, and the same call folds again after it.
    let call = nu_call();
    let started = SessionRecord::Tool(ToolRecord::Started { call: call.clone() });
    let completed = SessionRecord::Tool(ToolRecord::Completed {
        call,
        outcome: ToolOutcome::Success {
            text: "done".to_string(),
        },
        elapsed_millis: Some(9),
    });
    let records = [
        started.clone(),
        completed.clone(),
        auto_resolved(&nu_call(), true, Some("ls | sort")),
        started,
        completed,
    ];

    // -- Exec
    let (_fold, list) = fold_records(&records);

    // -- Check
    let [TranscriptEntry::Tool(first), TranscriptEntry::Tool(second)] = list.entries.as_slice()
    else {
        return Err("exactly two tool entries".into());
    };
    assert!(first.preview.is_some(), "the beat paints the settled twin");
    assert!(
        second.preview.is_some(),
        "the held card lands on the call that starts next"
    );
    Ok(())
}
