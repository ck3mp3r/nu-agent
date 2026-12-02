//! Teardown settlement of leaked permission gates.
//!
//! The guard under test is `GateTeardown`, declared in
//! `crate::conversation::state::permission`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex};

use agnt_kernel::PermissionRecord;
use agnt_kernel::bus::{
    FactRecord, OneshotTx, PermissionGate, StrictSubscription, TryReceiveError,
};

use crate::bus::Bus;
use crate::conversation::runtime::PendingPermissions;
use crate::protocol::event::PermissionDecision as ProtocolPermissionDecision;

use super::GateTeardown;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the runtime tears down with two gates still open, THEN the guard SHALL
/// settle exactly those two as `Cancelled`, publish `Idle`, and name each id in
/// a warning.
#[test]
fn gate_teardown_settles_every_open_gate() -> Result<()> {
    // -- Setup & Fixtures
    testing_logger::setup();
    let bus = Bus::default();
    let mut permission_rx = bus.dispositions().subscribe();
    let mut facts_rx = bus.facts().subscribe();
    let pending = empty_pending();
    let ids = ["perm-0000000000000001", "perm-0000000000000002"];
    for id in ids {
        park_gate(&pending, id);
    }

    // -- Exec
    drop(teardown(&pending, &bus));

    // -- Check: one terminal record per open gate. The map drains in no fixed
    // order, so the ids are compared as a set.
    let records = permission_records(&mut permission_rx);
    let mut settled = settled_ids(&records);
    let mut expected = ids.to_vec();
    settled.sort_unstable();
    expected.sort_unstable();
    assert_eq!(settled, expected, "every queued id must settle once");
    assert_eq!(
        last_gate_fact(&mut facts_rx),
        Some(FactRecord::PermissionGate(PermissionGate::Idle)),
        "the gate returns to idle"
    );
    assert!(pending_is_empty(&pending), "the guard drains the map");
    let warnings = captured_warnings();
    assert_eq!(
        warnings.len(),
        2,
        "one warning per settled gate: {warnings:?}"
    );
    for id in ids {
        assert!(
            warnings.iter().any(|warning| warning.contains(id)),
            "a warning must name {id}: {warnings:?}"
        );
    }
    Ok(())
}

/// WHEN the map is empty at drop, THEN the guard SHALL publish nothing and log
/// nothing.
#[test]
fn gate_teardown_settles_nothing_when_no_gate_is_open() -> Result<()> {
    // -- Setup & Fixtures
    testing_logger::setup();
    let _ = captured_warnings();
    let bus = Bus::default();
    let mut permission_rx = bus.dispositions().subscribe();
    let mut facts_rx = bus.facts().subscribe();
    let pending = empty_pending();

    // -- Exec
    drop(teardown(&pending, &bus));

    // -- Check
    assert_eq!(
        permission_records(&mut permission_rx),
        Vec::<PermissionRecord>::new(),
        "an empty map publishes no record"
    );
    assert_eq!(
        facts_rx.try_recv(),
        Err(TryReceiveError::Empty),
        "an empty map publishes no gate fact"
    );
    assert_eq!(captured_warnings(), Vec::<String>::new(), "nothing logged");
    Ok(())
}

/// WHEN the resolver's funnel removed an entry before it settled it, THEN the
/// guard SHALL settle only the entry still present at drop.
#[test]
fn gate_teardown_skips_a_gate_the_funnel_already_settled() -> Result<()> {
    // -- Setup & Fixtures
    testing_logger::setup();
    let _ = captured_warnings();
    let bus = Bus::default();
    let mut permission_rx = bus.dispositions().subscribe();
    let pending = empty_pending();
    let settled = "perm-0000000000000003";
    let open = "perm-0000000000000004";
    park_gate(&pending, settled);
    park_gate(&pending, open);
    // The funnel's move: remove the entry, then settle through the same seam.
    let sender = lock_pending(&pending)
        .remove(settled)
        .ok_or("should have parked a sender")?;
    drop(sender);

    // -- Exec
    drop(teardown(&pending, &bus));

    // -- Check
    let records = permission_records(&mut permission_rx);
    let settled_ids = settled_ids(&records);
    assert_eq!(
        settled_ids,
        vec![open],
        "the guard settles only what the map still holds"
    );
    let warnings = captured_warnings();
    assert_eq!(
        warnings.len(),
        1,
        "one warning per settled gate: {warnings:?}"
    );
    assert!(
        warnings[0].contains(open) && !warnings[0].contains(settled),
        "the warning names the gate that leaked: {warnings:?}"
    );
    Ok(())
}

/// WHEN the turn's guard and the runtime's guard both outlive a parked gate,
/// THEN they SHALL settle it exactly once — the first drop drains the map, so
/// the second finds nothing to publish or to warn about.
#[test]
fn gate_teardown_turn_and_runtime_guards_settle_a_gate_once() -> Result<()> {
    // -- Setup & Fixtures
    testing_logger::setup();
    let _ = captured_warnings();
    let bus = Bus::default();
    let mut permission_rx = bus.dispositions().subscribe();
    let mut facts_rx = bus.facts().subscribe();
    let pending = empty_pending();
    let id = "perm-0000000000000005";
    park_gate(&pending, id);
    // The turn's instance, built where the runtime builds the turn's resolver;
    // the runtime's instance, alive for the whole session.
    let turn_guard = teardown(&pending, &bus);
    let runtime_guard = teardown(&pending, &bus);

    // -- Exec: the turn ends while the runtime lives, then the runtime tears down.
    drop(turn_guard);
    drop(runtime_guard);

    // -- Check
    assert_eq!(
        settled_ids(&permission_records(&mut permission_rx)),
        vec![id],
        "the gate settles at most once across both scopes"
    );
    assert_eq!(
        last_gate_fact(&mut facts_rx),
        Some(FactRecord::PermissionGate(PermissionGate::Idle)),
        "the gate returns to idle once"
    );
    let warnings = captured_warnings();
    assert_eq!(
        warnings.len(),
        1,
        "one warning for the one gate that leaked: {warnings:?}"
    );
    Ok(())
}

// -- Test Support

/// A pending map with nothing parked on it.
fn empty_pending() -> PendingPermissions {
    Arc::new(StdMutex::new(HashMap::new()))
}

/// The guard the runtime owns, built from the two concerns it publishes on.
fn teardown(pending: &PendingPermissions, bus: &Bus) -> GateTeardown {
    GateTeardown::new(
        Arc::clone(pending),
        bus.dispositions().clone(),
        bus.facts().clone(),
    )
}

/// Park one prompted call on the map, exactly as the resolver does before it
/// awaits the answer. The receiver is dropped: the wait is what a teardown
/// takes away.
fn park_gate(pending: &PendingPermissions, request_id: &str) {
    let (tx, rx) = OneshotTx::<ProtocolPermissionDecision>::channel("permission");
    drop(rx);
    lock_pending(pending).insert(request_id.to_string(), tx);
}

/// The pending map, recovered if a submitter panicked while holding it.
fn lock_pending(
    pending: &PendingPermissions,
) -> std::sync::MutexGuard<'_, HashMap<String, OneshotTx<ProtocolPermissionDecision>>> {
    pending
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn pending_is_empty(pending: &PendingPermissions) -> bool {
    lock_pending(pending).is_empty()
}

/// Every gate record already queued on the dispositions subscriber.
fn permission_records(rx: &mut StrictSubscription<PermissionRecord>) -> Vec<PermissionRecord> {
    let mut records = Vec::new();
    while let Ok(record) = rx.try_recv() {
        records.push(record);
    }
    records
}

/// The request ids of `records`, which must all be `Cancelled` with no rule
/// identity — a teardown knows no matched rule.
fn settled_ids(records: &[PermissionRecord]) -> Vec<&str> {
    records
        .iter()
        .map(|record| match record {
            PermissionRecord::Cancelled {
                request_id,
                rule_identity,
            } => {
                assert_eq!(rule_identity, "", "a teardown settles no rule identity");
                request_id.as_str()
            }
            other => panic!("expected a cancelled record, got {other:?}"),
        })
        .collect()
}

/// The last gate fact already queued, if any.
fn last_gate_fact(rx: &mut agnt_kernel::bus::Subscription<FactRecord>) -> Option<FactRecord> {
    let mut last = None;
    while let Ok(fact) = rx.try_recv() {
        last = Some(fact);
    }
    last
}

/// Every warning logged on this thread since the test set up, read as it is
/// drained.
///
/// `testing_logger` captures into a thread-local buffer, so two tests never see
/// each other's records.
fn captured_warnings() -> Vec<String> {
    let found = std::cell::RefCell::new(Vec::new());
    testing_logger::validate(|logs| {
        *found.borrow_mut() = logs
            .iter()
            .filter(|log| log.level == log::Level::Warn)
            .map(|log| log.body.clone())
            .collect();
    });
    found.into_inner()
}
