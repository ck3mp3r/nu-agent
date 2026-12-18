use super::super::harness::*;
use super::super::*;

use agnt_kernel::bus::{CommandFacts, CompactionAvailability, FactRecord, NarrationEvent};
use agnt_kernel::{CompactionRecord, NoticeKind, SessionRecord};

use crate::conversation::compaction::availability::{NOTHING_TO_SUMMARIZE, NOTHING_TO_UNDO};
use crate::session::management::SessionPersistence;

#[tokio::test]
async fn run_compaction_without_a_session_is_a_noop() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = make_runtime(text_model("unused"))?;
    fixture.runtime.final_session_id = None;

    // -- Exec
    fixture
        .runtime
        .run_compaction(CompactionSource::Manual)
        .await
        .map_err(|e| format!("compaction without a session must succeed: {e}"))?;

    // -- Check
    assert_eq!(fixture.runtime.current_session_id(), None);
    Ok(())
}

/// WHEN `/compact` runs on a session holding no conversation, THEN THE runtime
/// SHALL publish the pair that says a sweep would cut nothing and SHALL narrate
/// the refusal, running no sweep at all: the gate and the sweep's own planner
/// agree, so the command the surface dims and the answer it prints are one truth.
#[tokio::test]
async fn run_compaction_on_an_empty_session_is_a_noop() -> Result<()> {
    // -- Setup & Fixtures: a runtime attached to an empty in-memory conversation.
    let mut fixture = make_runtime(text_model("unused"))?;
    let mut rows = fixture.runtime.bus.stream().subscribe();
    let mut facts = fixture.runtime.bus.facts().subscribe();
    let mut spoken = fixture.runtime.bus.narration().subscribe();

    // -- Exec
    fixture
        .runtime
        .run_compaction(CompactionSource::Manual)
        .await
        .map_err(|e| format!("compaction of an empty session must succeed: {e}"))?;

    // -- Check: the pair the gate read says neither command has work.
    assert_eq!(
        facts.try_recv()?,
        FactRecord::CommandAvailability(CommandFacts {
            compact: CompactionAvailability::Unavailable(NOTHING_TO_SUMMARIZE.to_string()),
            uncompact: CompactionAvailability::Unavailable(NOTHING_TO_UNDO.to_string()),
        }),
        "an empty session publishes the both-dim pair"
    );

    // -- Check: the refusal narrates the pair's reason as a footer warning, no
    // notice record is persisted, and no sweep started.
    let event = spoken.try_recv()?;
    let NarrationEvent::SystemMessage { kind, text } = event else {
        return Err("the refusal narrates a system message".into());
    };
    assert_eq!(kind, NoticeKind::Warning, "the narration is a warning");
    assert_eq!(
        text, NOTHING_TO_SUMMARIZE,
        "the narration is the pair's reason"
    );
    let mut records = Vec::new();
    while let Ok(record) = rows.try_recv() {
        records.push(record);
    }
    assert!(
        !records
            .iter()
            .any(|record| matches!(record, SessionRecord::Notice(_))),
        "a transient refusal SHALL NOT persist a notice record: {records:?}"
    );
    assert!(
        !records.iter().any(|record| matches!(
            record,
            SessionRecord::Compaction(CompactionRecord::Started { .. })
        )),
        "no sweep ran: {records:?}"
    );
    assert_eq!(fixture.runtime.current_session_id(), Some("test-session"));
    Ok(())
}

#[tokio::test]
async fn run_compaction_summarizes_a_populated_session() -> Result<()> {
    // -- Setup & Fixtures
    // The conversation lives in the rig-memory store, which is what a run loads.
    let mut fixture = make_runtime(text_model("unused"))?;
    let store = fixture
        .runtime
        .session
        .inner_memory()
        .rig_store("test-session")
        .await
        .map_err(|e| format!("rig store should open: {e:?}"))?;
    let mut conversation = rig_memory::load(&*store, "test-session")?;
    conversation.extend([
        crate::types::Message::user("first"),
        crate::types::Message::assistant("reply"),
        crate::types::Message::user("second"),
        crate::types::Message::assistant("second reply"),
    ]);
    rig_memory::save(&*store, "test-session", &mut conversation)?;

    // -- Exec
    fixture
        .runtime
        .run_compaction(CompactionSource::Manual)
        .await
        .map_err(|e| format!("compaction should succeed: {e}"))?;

    // -- Check
    // The log records the splice under the `rig.compaction` author.
    let stored = rig_memory::load(&*store, "test-session")?;
    let first = stored
        .entries()
        .next()
        .ok_or("the compacted conversation is non-empty")?;
    assert_eq!(
        first.author,
        Some(&rig_memory::summary_author()),
        "a successful compaction must splice the summary under rig.compaction"
    );
    Ok(())
}
