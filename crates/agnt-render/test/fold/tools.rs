//! The tool-gate rows: a call's one entry for its whole life, and the card a
//! gate beat, a policy decision or the door puts on it.

use super::support::*;

use crate::transcript::entry::TranscriptEntry;
use crate::transcript::fold::{NoDoor, TranscriptFold};
use crate::transcript::renderer::ItemStatus;
use agnt_kernel::{
    AutoResolution, PermissionRecord, SessionId, SessionLifecycle, SessionRecord, ToolCall,
    ToolOutcome, ToolRecord,
};

/// WHEN a `nu` call starts in a live run, THEN the fold SHALL stamp the bound the
/// call gave itself, and WHEN the call settles, THEN that bound SHALL be
/// cleared.
#[test]
fn test_fold_live_nu_call_carries_its_requested_bound_until_it_settles() -> Result<()> {
    // -- Setup & Fixtures
    let call = ToolCall::new(
        "nu",
        agnt_kernel::ToolSource::Builtin,
        r#"{"command":"ls","timeout_seconds":30}"#,
    );
    let started = SessionRecord::Tool(ToolRecord::Started { call: call.clone() });

    // -- Exec: the call starts, then settles with no measure.
    let (_fold, running) = fold_records(std::slice::from_ref(&started));
    let (_fold, settled) = fold_records(&[
        started,
        SessionRecord::Tool(ToolRecord::Completed {
            call,
            outcome: ToolOutcome::Success {
                text: "done".to_string(),
            },
            elapsed_millis: None,
        }),
    ]);

    // -- Check
    let [TranscriptEntry::Tool(entry)] = running.entries.as_slice() else {
        return Err("exactly one tool entry".into());
    };
    assert_eq!(
        entry.requested_seconds,
        Some(30),
        "the bound is the call's own timeout_seconds"
    );
    let [TranscriptEntry::Tool(entry)] = settled.entries.as_slice() else {
        return Err("exactly one tool entry".into());
    };
    assert_eq!(
        entry.requested_seconds, None,
        "a settled call carries no bound"
    );
    Ok(())
}

/// WHEN a `nu` call names no timeout, THEN the fold SHALL stamp the shared
/// default; a call that is no `nu` command carries no bound at all.
#[test]
fn test_fold_requested_bound_defaults_for_a_nu_command_only() -> Result<()> {
    // -- Setup & Fixtures
    let defaulted = ToolCall::new(
        "nu",
        agnt_kernel::ToolSource::Builtin,
        r#"{"command":"ls"}"#,
    );
    let commandless = ToolCall::new("nu", agnt_kernel::ToolSource::Builtin, r#"{"script":"ls"}"#);
    let read = ToolCall::new(
        "read",
        agnt_kernel::ToolSource::Unknown,
        r#"{"path":"a.rs"}"#,
    );
    let bound = |call: ToolCall| -> Result<Option<u64>> {
        let record = SessionRecord::Tool(ToolRecord::Started { call });
        let (_fold, list) = fold_records(&[record]);
        match list.entries.as_slice() {
            [TranscriptEntry::Tool(entry)] => Ok(entry.requested_seconds),
            _ => Err("exactly one tool entry".into()),
        }
    };

    // -- Exec & Check
    assert_eq!(
        bound(defaulted)?,
        Some(120),
        "a command with no timeout takes the shared default"
    );
    assert_eq!(
        bound(commandless)?,
        None,
        "a `nu` call naming no command carries no bound"
    );
    assert_eq!(bound(read)?, None, "another tool carries no bound");
    Ok(())
}

/// WHEN a replayed log folds a `nu` call, THEN the entry SHALL carry no bound —
/// whatever the session boundary says, and whatever the surface latches.
#[test]
fn test_fold_replayed_nu_call_carries_no_bound() -> Result<()> {
    // -- Setup & Fixtures: a hydrated session, then the call it started.
    let call = nu_call();
    let hydrated = SessionRecord::Session(SessionLifecycle::Started {
        session_id: SessionId::new("session-1"),
        hydrated: true,
    });
    let started = SessionRecord::Tool(ToolRecord::Started { call });

    // -- Exec: the hydrated start opens the replay, and a surface may latch it.
    let (_fold, replayed) = fold_records(&[hydrated, started.clone()]);
    let mut fold = TranscriptFold::default();
    let mut list = TestList::default();
    fold.set_replay(true);
    fold.apply(&mut list, &started, &NoDoor, None);

    // -- Check
    for (list, case) in [
        (&replayed, "a hydrated log"),
        (&list, "the surface's latch"),
    ] {
        let [TranscriptEntry::Tool(entry)] = list.entries.as_slice() else {
            return Err("exactly one tool entry".into());
        };
        assert_eq!(entry.requested_seconds, None, "{case} carries no bound");
    }
    Ok(())
}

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
