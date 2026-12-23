//! The tool-gate rows: a call's one entry for its whole life, and the card a
//! gate beat, a policy decision or the door puts on it.

use super::support::*;

use crate::transcript::entry::TranscriptEntry;
use crate::transcript::fold::TranscriptFold;
use crate::transcript::renderer::ItemStatus;
use agnt_kernel::{AutoResolution, PermissionRecord, SessionRecord, ToolOutcome, ToolRecord};

/// WHEN a call starts and settles, THEN the list SHALL hold exactly one tool
/// entry, settled in place with its disposition, body, and measure.
#[test]
fn test_fold_tool_call_is_one_entry_for_its_whole_life() -> Result<()> {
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
    ];

    // -- Exec
    let (fold, list) = fold_records(&records);

    // -- Check
    let [TranscriptEntry::Tool(tool)] = list.entries.as_slice() else {
        return Err("exactly one tool entry".into());
    };
    assert_eq!(tool.status, ItemStatus::Done);
    assert_eq!(tool.elapsed_millis, Some(9));
    assert_eq!(fold.frontier(), None);
    Ok(())
}

/// WHEN the gate's beat lands on a started call, THEN its content SHALL form the
/// card on that call's own entry.
#[test]
fn test_fold_gate_beat_lands_the_card_on_the_call() -> Result<()> {
    // -- Setup & Fixtures
    let call = nu_call();
    let records = [
        SessionRecord::Tool(ToolRecord::Started { call: call.clone() }),
        beat(call, true, Some("ls | sort")),
    ];

    // -- Exec
    let (_fold, list) = fold_records(&records);

    // -- Check
    let [TranscriptEntry::Tool(tool)] = list.entries.as_slice() else {
        return Err("exactly one tool entry".into());
    };
    assert!(tool.preview.is_some(), "the beat's content is the card");
    Ok(())
}

/// WHEN a card arrives before its call, THEN it SHALL be held and land when the
/// call's own `Started` record folds.
#[test]
fn test_fold_card_before_its_call_lands_when_the_call_starts() -> Result<()> {
    // -- Setup & Fixtures
    let call = nu_call();
    let held = beat(call.clone(), true, Some("ls | sort"));
    let started = SessionRecord::Tool(ToolRecord::Started { call });

    // -- Exec
    let (_fold, list) = fold_records(&[held, started]);

    // -- Check
    let [TranscriptEntry::Tool(tool)] = list.entries.as_slice() else {
        return Err("exactly one tool entry".into());
    };
    assert!(tool.preview.is_some(), "the held card lands on the call");
    Ok(())
}

/// WHEN a call starts with no beat, THEN the door SHALL card it; and WHEN a beat
/// then answers none, THEN the door's card SHALL be cleared.
#[test]
fn test_fold_door_cards_a_call_and_a_beat_clears_it() -> Result<()> {
    // -- Setup & Fixtures
    let call = nu_call();
    let mut fold = TranscriptFold::default();
    let mut list = TestList::default();
    let started = SessionRecord::Tool(ToolRecord::Started { call: call.clone() });

    // -- Exec
    fold.apply(&mut list, &started, &TestDoor("ls | sort"), None);
    let door_carded = matches!(
        list.entries.as_slice(),
        [TranscriptEntry::Tool(tool)] if tool.preview.is_some()
    );
    fold.apply(
        &mut list,
        &beat(call, false, None),
        &TestDoor("ls | sort"),
        None,
    );

    // -- Check
    assert!(door_carded, "the door cards a call no beat answered");
    let [TranscriptEntry::Tool(tool)] = list.entries.as_slice() else {
        return Err("exactly one tool entry".into());
    };
    assert!(
        tool.preview.is_none(),
        "the beat's absence outranks the door"
    );
    Ok(())
}

/// WHEN a policy allowed a call with content, THEN that content SHALL form the
/// card on the call's own entry.
#[test]
fn test_fold_auto_resolved_allow_lands_the_card() -> Result<()> {
    // -- Setup & Fixtures
    let call = nu_call();
    let records = [
        SessionRecord::Tool(ToolRecord::Started { call: call.clone() }),
        SessionRecord::Permission(PermissionRecord::AutoResolved {
            rule_identity: "tool:nu".to_string(),
            action: AutoResolution::Allow,
            reason: None,
            call_id: Some(call.id().clone()),
            shows_preview: true,
            preview: Some("ls | sort".to_string()),
        }),
    ];

    // -- Exec
    let (_fold, list) = fold_records(&records);

    // -- Check
    let [TranscriptEntry::Tool(tool)] = list.entries.as_slice() else {
        return Err("exactly one tool entry".into());
    };
    assert!(tool.preview.is_some());
    Ok(())
}
