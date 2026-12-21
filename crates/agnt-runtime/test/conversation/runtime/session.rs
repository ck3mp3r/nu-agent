//! Compaction against a model slot no build has filled.
//!
//! The compactor is the slot's second consumer and never owns a build, so a
//! `/compact` that arrives before the first build yields: the request is the row
//! it is — asked for, not started — and no sweep begins. The attempt after the
//! build lands sweeps.

use std::sync::atomic::Ordering;

use agnt_kernel::{CompactionRecord, CompactionSource, NoticeRecord, SessionRecord};

use crate::conversation::runtime::model::model_test::{PendingFixture, pending_fixture};
use crate::session::management::SessionPersistence;
use crate::types::Message;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixture

/// A conversation the runtime's compactor summarizes: the settings keep one
/// token, so a short conversation is still cut.
fn seed_messages() -> Vec<Message> {
    vec![
        Message::user("first"),
        Message::assistant("reply"),
        Message::user("second"),
        Message::assistant("second reply"),
    ]
}

/// Seed `session_id`'s conversation with `messages`, so the sweep has something
/// to cut.
async fn seed_conversation(
    fixture: &PendingFixture,
    session_id: &str,
    messages: &[Message],
) -> Result<()> {
    let store = fixture
        .runtime
        .session
        .inner_memory()
        .rig_store(session_id)
        .await
        .map_err(|e| format!("the rig store should open: {e:?}"))?;
    let mut conversation = rig_memory::load(&*store, session_id)?;
    conversation.extend(messages.iter().cloned());
    rig_memory::save(&*store, session_id, &mut conversation)?;
    Ok(())
}

/// The ladder rows and the notices `rx` carries, in publication order.
///
/// A sweep with nothing to summarize publishes no ladder row at all: its answer
/// is the notice, so the two are drained together or the no-op reads as silence.
fn ladder_rows(
    rx: &mut agnt_kernel::bus::Subscription<SessionRecord>,
) -> (Vec<CompactionRecord>, Vec<NoticeRecord>) {
    let mut rows = Vec::new();
    let mut notices = Vec::new();
    while let Ok(record) = rx.try_recv() {
        match record {
            SessionRecord::Compaction(row) => rows.push(row),
            SessionRecord::Notice(notice) => notices.push(notice),
            _ => {}
        }
    }
    (rows, notices)
}

// endregion: --- Fixture

// region:    --- Tests

/// WHEN `/compact` runs against a never-built slot, THEN the request row SHALL
/// be published and no sweep SHALL start; WHEN the first build has landed, THEN
/// the next attempt SHALL sweep.
#[tokio::test]
async fn a_never_built_slot_yields_the_sweep_until_the_first_build() -> Result<()> {
    // -- Setup & Fixtures: a conversation the sweep would cut, so only the
    // empty slot stands between the attempt and the sweep.
    let mut fixture = pending_fixture("the summary")?;
    let session_id = fixture.session_id.clone();
    seed_conversation(&fixture, &session_id, &seed_messages()).await?;
    let mut rows = fixture.runtime.bus.stream().subscribe();

    // -- Exec: `/compact` before any build.
    fixture
        .runtime
        .run_compaction(CompactionSource::Manual)
        .await
        .map_err(|e| format!("a yielded sweep is not a failure: {e}"))?;

    // -- Check: the request is the only row, no sweep began, and no build was
    // asked for.
    let (published, notices) = ladder_rows(&mut rows);
    assert_eq!(
        published,
        vec![CompactionRecord::Requested {
            source: CompactionSource::Manual
        }],
        "a sweep that cannot read the model reports the request only"
    );
    assert!(
        notices.is_empty(),
        "a yielded sweep answers nothing: it has not read the conversation"
    );
    assert_eq!(
        fixture.builds.load(Ordering::SeqCst),
        0,
        "the compactor never owns a build"
    );

    // -- Exec: the first build lands through the turn path's own entry, then
    // `/compact` runs again.
    fixture
        .runtime
        .ensure_active_model()
        .await
        .map_err(|e| format!("the first use should build the model: {e}"))?;
    fixture
        .runtime
        .run_compaction(CompactionSource::Manual)
        .await
        .map_err(|e| format!("the sweep should run: {e}"))?;

    // -- Check: the sweep ran on the model the build landed.
    let (published, notices) = ladder_rows(&mut rows);
    assert!(
        !published
            .iter()
            .any(|row| matches!(row, CompactionRecord::Requested { .. })),
        "an attempt that reads the model asks for nothing; got {published:?}"
    );
    assert!(
        published
            .iter()
            .any(|row| matches!(row, CompactionRecord::Completed { .. })),
        "the sweep completes once the build lands; got {published:?}"
    );
    assert!(
        notices.is_empty(),
        "a sweep with something to cut answers with its summary, not a notice: {notices:?}"
    );
    assert_eq!(
        fixture.builds.load(Ordering::SeqCst),
        1,
        "the first build is the only one"
    );
    Ok(())
}

/// IF `/compact` runs twice against a never-built slot, THEN both attempts SHALL
/// yield and the build debt SHALL stay with the turn path.
#[tokio::test]
async fn every_attempt_on_a_never_built_slot_yields() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = pending_fixture("the summary")?;
    let session_id = fixture.session_id.clone();
    seed_conversation(&fixture, &session_id, &seed_messages()).await?;
    let mut rows = fixture.runtime.bus.stream().subscribe();

    // -- Exec & Check: two attempts, one request each, no sweep.
    for _ in 0..2 {
        fixture
            .runtime
            .run_compaction(CompactionSource::Manual)
            .await
            .map_err(|e| format!("a yielded sweep is not a failure: {e}"))?;
        let (published, _) = ladder_rows(&mut rows);
        assert_eq!(
            published,
            vec![CompactionRecord::Requested {
                source: CompactionSource::Manual
            }],
            "each attempt on an empty slot reports the request only"
        );
    }
    assert_eq!(
        fixture.builds.load(Ordering::SeqCst),
        0,
        "no attempt reaches the provider"
    );
    Ok(())
}

/// IF the compactor is asked to sweep while its cell holds no model, THEN it
/// SHALL report the failure and summarize nothing on an unbuilt model.
#[tokio::test]
async fn the_compactor_reports_an_empty_cell_without_summarizing() -> Result<()> {
    // -- Setup & Fixtures: the sweep's model is the shared cell, and nothing
    // has built into it, so only the missing model stands between the call and
    // the summary.
    let fixture = pending_fixture("the summary")?;
    let session_id = fixture.session_id.clone();
    seed_conversation(&fixture, &session_id, &seed_messages()).await?;
    let store = fixture
        .runtime
        .session
        .inner_memory()
        .rig_store(&session_id)
        .await
        .map_err(|e| format!("the rig store should open: {e:?}"))?;
    let mut rows = fixture.runtime.bus.stream().subscribe();

    // -- Exec
    let outcome = fixture
        .runtime
        .compaction()
        .compact(store, &session_id, false, CompactionSource::Manual)
        .await;

    // -- Check
    assert!(
        outcome.is_err(),
        "an empty cell is not a model to summarize with"
    );
    let (published, _) = ladder_rows(&mut rows);
    assert!(
        published
            .iter()
            .any(|row| matches!(row, CompactionRecord::Failed { .. })),
        "the failure is published as a Failed row; got {published:?}"
    );
    assert!(
        !published
            .iter()
            .any(|row| matches!(row, CompactionRecord::Completed { .. })),
        "no sweep completes on an unbuilt model; got {published:?}"
    );
    assert_eq!(
        fixture.builds.load(Ordering::SeqCst),
        0,
        "the compactor never builds the model it lacks"
    );
    Ok(())
}

// endregion: --- Tests
