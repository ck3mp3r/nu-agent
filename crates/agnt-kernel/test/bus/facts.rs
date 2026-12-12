//! Facts-contract tests: latest-wins, droppable snapshots.

use std::collections::BTreeMap;

use crate::bus::{
    ActiveModel, CommandFacts, CompactionAvailability, FactRecord, Facts, McpServerUsability,
    ReceiveError, TryReceiveError, WorkerPhase,
};

/// A model fact for a bare identity, with no level selected.
fn model_fact(model: impl Into<String>) -> FactRecord {
    FactRecord::ActiveModelIdentity(ActiveModel {
        model: model.into(),
        level: None,
    })
}

use crate::test_support::Result;

/// Folding the surviving suffix of a lagged facts consumer reaches the latest
/// state for every field family. Every record is a whole value, so a lost
/// intermediate snapshot costs no state.
#[tokio::test]
async fn test_facts_lagged_prefix_folds_to_latest_state() -> Result<()> {
    // -- Setup & Fixtures
    let facts = Facts::new();
    let mut rx = facts.subscribe();
    const FLOOD: usize = 1_000;

    // -- Exec
    for i in 0..FLOOD {
        let _ = facts.publish(model_fact(format!("model-{i}")));
        let _ = facts.publish(FactRecord::McpServerState {
            server: "files".to_string(),
            state: if i % 2 == 0 {
                McpServerUsability::Enabled
            } else {
                McpServerUsability::Failed
            },
            error: None,
        });
        let _ = facts.publish(FactRecord::WorkerPhase(if i + 1 == FLOOD {
            WorkerPhase::Idle
        } else {
            WorkerPhase::Busy
        }));
    }
    drop(facts);

    // -- Check
    let mut models: Vec<String> = Vec::new();
    let mut mcp: Option<McpServerUsability> = None;
    let mut phase: Option<WorkerPhase> = None;
    loop {
        match rx.recv().await {
            Ok(fact) => match fact {
                FactRecord::ActiveModelIdentity(model) => models.push(model.model),
                FactRecord::McpServerState { state, .. } => mcp = Some(state),
                FactRecord::WorkerPhase(next) => phase = Some(next),
                other => panic!("unexpected fact while draining: {other:?}"),
            },
            Err(ReceiveError::Lagged(_)) => continue,
            Err(ReceiveError::Closed) => break,
        }
    }
    assert!(
        !models.is_empty(),
        "the surviving suffix must still carry the model family"
    );
    let newest_model = format!("model-{}", FLOOD - 1);
    assert_eq!(
        models.last().map(String::as_str),
        Some(newest_model.as_str()),
        "the newest snapshot must survive the lag"
    );
    let mut ordered: BTreeMap<u64, ()> = BTreeMap::new();
    for model in &models {
        let index: u64 = model.trim_start_matches("model-").parse()?;
        ordered.insert(index, ());
    }
    let highest = ordered.keys().next_back().ok_or("the last model index")?;
    assert_eq!(
        *highest,
        (FLOOD - 1) as u64,
        "folding the surviving suffix must reach the latest model"
    );
    assert_eq!(
        mcp,
        Some(if (FLOOD - 1).is_multiple_of(2) {
            McpServerUsability::Enabled
        } else {
            McpServerUsability::Failed
        }),
        "folding the surviving suffix must reach the latest MCP state"
    );
    assert_eq!(
        phase,
        Some(WorkerPhase::Idle),
        "folding the surviving suffix must reach the latest worker phase"
    );
    Ok(())
}

/// Without lag, facts arrive in publication order and none is missing — the
/// prefix equivalence the contract promises.
#[tokio::test]
async fn test_facts_under_capacity_arrive_complete() -> Result<()> {
    // -- Setup & Fixtures
    let facts = Facts::new();
    let mut rx = facts.subscribe();

    // -- Exec
    for i in 0..8 {
        facts
            .publish(model_fact(format!("model-{i}")))
            .map_err(|e| format!("facts should accept with a subscriber: {e:?}"))?;
    }
    drop(facts);

    // -- Check
    let mut seen: Vec<String> = Vec::new();
    loop {
        match rx.recv().await {
            Ok(FactRecord::ActiveModelIdentity(model)) => seen.push(model.model),
            Ok(other) => panic!("unexpected fact: {other:?}"),
            Err(ReceiveError::Lagged(dropped)) => {
                panic!("under capacity, {dropped} dropped is a contract violation")
            }
            Err(ReceiveError::Closed) => break,
        }
    }
    assert_eq!(
        seen,
        (0..8).map(|i| format!("model-{i}")).collect::<Vec<_>>(),
        "under capacity, facts must arrive complete and in order"
    );
    Ok(())
}

/// WHEN a surface holds no answer from the runtime yet, THE default pair SHALL
/// say both gated commands have nothing to do: a session the runtime has not
/// read offers neither, so the pre-fact window cannot show a command that would
/// do nothing.
///
/// The two reasons are the kernel's own pre-fact texts. The runtime's predicate
/// carries the sweep's sentence in its own crate; the kernel cannot name it, and
/// the window that shows this default is the producer of this text.
#[test]
fn test_facts_command_facts_default_is_both_unavailable() -> Result<()> {
    // -- Setup & Fixtures
    let default = CommandFacts::default();

    // -- Check: no command is offered before the runtime answers.
    let compact_reason = match &default.compact {
        CompactionAvailability::Unavailable(reason) => reason,
        CompactionAvailability::Available => {
            return Err("a surface with no answer SHALL NOT offer the sweep".into());
        }
    };
    let uncompact_reason = match &default.uncompact {
        CompactionAvailability::Unavailable(reason) => reason,
        CompactionAvailability::Available => {
            return Err("a surface with no answer SHALL NOT offer the undo".into());
        }
    };

    // -- Check: each reason is the kernel's own sentence for its command.
    assert!(
        compact_reason.starts_with("Nothing to compact"),
        "the sweep's pre-fact reason names the sweep: {compact_reason:?}"
    );
    assert!(
        uncompact_reason.starts_with("Nothing to undo"),
        "the undo's pre-fact reason names the undo: {uncompact_reason:?}"
    );
    assert_ne!(
        compact_reason, uncompact_reason,
        "one reason per command, so a row never prints the other's sentence"
    );
    Ok(())
}

// -- Attach replay

/// WHEN a family publishes before a consumer attaches, THEN THE subscription
/// SHALL deliver that family's latest value first, exactly once, before any
/// live publish.
#[tokio::test]
async fn test_facts_attach_replays_the_latest_of_every_published_family() -> Result<()> {
    // -- Setup & Fixtures: two families publish before anyone attaches.
    let facts = Facts::new();
    for i in 0..3 {
        // No subscriber yet: the ring refuses the record, the retention keeps it.
        let _ = facts.publish(model_fact(format!("model-{i}")));
    }
    // No subscriber yet: the ring refuses these, the retention keeps them.
    let _ = facts.publish(FactRecord::WorkerPhase(WorkerPhase::Busy));
    let _ = facts.publish(FactRecord::WorkerPhase(WorkerPhase::Idle));

    // -- Exec: attach, then publish once more.
    let mut rx = facts.subscribe();
    facts
        .publish(FactRecord::ActiveAgentIdentity("late".to_string()))
        .map_err(|e| format!("the live publish needs the new subscriber: {e:?}"))?;
    drop(facts);

    // -- Check: the latest of each family, once, in family order, then live.
    assert_eq!(
        drain_tags(&mut rx).await,
        vec![
            "worker:Idle".to_string(),
            "model:model-2".to_string(),
            "agent:late".to_string(),
        ],
        "attach replays the retained latest per family, then the live record"
    );
    Ok(())
}

/// WHEN a family has never published, THEN it SHALL appear only on its first
/// publish — the replay is a snapshot of what exists, not a placeholder per
/// variant.
#[tokio::test]
async fn test_facts_attach_replays_no_placeholder_for_an_unpublished_family() -> Result<()> {
    // -- Setup & Fixtures
    let facts = Facts::new();
    // No subscriber yet: the ring refuses the record, the retention keeps it.
    let _ = facts.publish(FactRecord::WorkerPhase(WorkerPhase::Busy));
    let mut rx = facts.subscribe();

    // -- Exec
    facts
        .publish(model_fact("model-1"))
        .map_err(|e| format!("the live publish needs the new subscriber: {e:?}"))?;
    drop(facts);

    // -- Check: one replay, then the family that had never published.
    assert_eq!(
        drain_tags(&mut rx).await,
        vec!["worker:Busy".to_string(), "model:model-1".to_string()],
        "an unpublished family has no snapshot to replay"
    );
    Ok(())
}

/// WHEN a consumer attaches after the ring lagged past capacity, THEN the new
/// subscription SHALL replay the retained latest again: attaching is catching
/// up, whatever the ring lost.
#[tokio::test]
async fn test_facts_reattach_after_lag_replays_the_retained_latest() -> Result<()> {
    // -- Setup & Fixtures: one family floods past the ring's capacity.
    let facts = Facts::new();
    let mut lagged = facts.subscribe();
    for i in 0..(Facts::capacity() + 8) {
        let _ = facts.publish(model_fact(format!("model-{i}")));
    }

    // -- Exec: the lagged consumer lags, and a fresh attach reads the state.
    let lagged_read = lagged.try_recv();
    let mut fresh = facts.subscribe();
    drop(facts);

    // -- Check
    assert!(
        matches!(lagged_read, Err(TryReceiveError::Lagged(_))),
        "the flood must lag the standing consumer, got {lagged_read:?}"
    );
    assert_eq!(
        drain_tags(&mut fresh).await,
        vec![format!("model:model-{}", Facts::capacity() + 7)],
        "a fresh attach replays the retained latest even after the ring lagged"
    );
    Ok(())
}

/// A record's family and value, as the replay-assertion tag.
fn fact_tag(fact: &FactRecord) -> String {
    match fact {
        FactRecord::WorkerPhase(phase) => format!("worker:{phase:?}"),
        FactRecord::ActiveModelIdentity(model) => format!("model:{}", model.identity()),
        FactRecord::ActiveAgentIdentity(agent) => format!("agent:{agent}"),
        other => format!("other:{other:?}"),
    }
}

/// The tags of every record the subscription still holds, in arrival order.
async fn drain_tags(rx: &mut crate::bus::Subscription<FactRecord>) -> Vec<String> {
    let mut tags = Vec::new();
    loop {
        match rx.recv().await {
            Ok(fact) => tags.push(fact_tag(&fact)),
            Err(ReceiveError::Closed) => return tags,
            Err(ReceiveError::Lagged(dropped)) => {
                panic!("no drain should lag here: {dropped} dropped")
            }
        }
    }
}
