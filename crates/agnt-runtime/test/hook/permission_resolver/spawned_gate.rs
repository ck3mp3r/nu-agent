//! The gate's own task: the settle survives the caller's drop.
//!
//! The caller's `resolve()` future sits inside the tool call's tree, which the
//! wrapper's cancel race drops mid-poll. The settle that clears the card lives
//! in a task of its own, so a dropped caller abandons only the result await.

use std::time::Duration;

use super::*;

use crate::bus::RequestCancel;

// region:    --- Support

/// Spawn the resolver against the bus's concerns, as the turn's tool dispatch
/// does.
fn spawn_resolve(
    resolver: &InteractivePermissionResolver,
    bus: &Bus,
) -> tokio::task::JoinHandle<PermissionDecision> {
    let resolver = resolver.clone();
    let bus = bus.clone();
    tokio::spawn(async move {
        resolver
            .resolve(
                ASK_TOOL,
                "{}",
                None,
                bus.dispositions(),
                bus.facts(),
                bus.cancel(),
            )
            .await
    })
}

/// The next gate record on `permission_rx`.
async fn next_permission(
    permission_rx: &mut agnt_kernel::bus::StrictSubscription<PermissionRecord>,
) -> Result<PermissionRecord> {
    tokio::time::timeout(Duration::from_secs(2), permission_rx.recv())
        .await
        .map_err(|_| "timed out waiting for a permission record")?
        .map_err(|_| "expected a permission record".into())
}

/// The id of the gate the resolver has just published.
async fn await_requested(
    permission_rx: &mut agnt_kernel::bus::StrictSubscription<PermissionRecord>,
) -> Result<agnt_kernel::RequestId> {
    match next_permission(permission_rx).await? {
        PermissionRecord::Requested { request_id, .. } => Ok(request_id),
        other => Err(format!("expected a Requested record, got {other:?}").into()),
    }
}

/// The id a `Cancelled` record names, asserting the record is one.
fn cancelled_id(record: PermissionRecord) -> Result<String> {
    match record {
        PermissionRecord::Cancelled { request_id, .. } => Ok(request_id.as_str().to_string()),
        other => Err(format!("expected a Cancelled record, got {other:?}").into()),
    }
}

/// Whether `request_id` is still parked on the resolver's map.
fn is_pending(resolver: &InteractivePermissionResolver, request_id: &str) -> Result<bool> {
    Ok(resolver
        .pending
        .lock()
        .map_err(|_| "pending lock poisoned")?
        .contains_key(request_id))
}

// endregion: --- Support

// region:    --- Tests

/// WHEN the wrapper's cancel race drops the caller's await with the gate still
/// parked, THEN THE gate's task SHALL still publish exactly one `Cancelled`
/// naming the request and remove the map entry.
#[tokio::test]
async fn test_hook_permission_resolver_spawned_gate_settles_after_the_caller_is_dropped()
-> Result<()> {
    // -- Setup & Fixtures
    let (resolver, bus) = make_interactive(ask_global_with_read_allowed_config());
    let mut permission_rx = bus.dispositions().subscribe();
    let resolve_task = spawn_resolve(&resolver, &bus);
    let request_id = await_requested(&mut permission_rx).await?;

    // -- Exec: the stop lands, then the caller's future is dropped where it
    // stands — the wrapper's arm winning the race.
    bus.cancel()
        .request_cancel()
        .await
        .map_err(|e| format!("cancel must publish: {e}"))?;
    resolve_task.abort();

    // -- Check
    assert_eq!(
        cancelled_id(next_permission(&mut permission_rx).await?)?,
        request_id.as_str(),
        "the gate settles at the cancel, not at the caller's return"
    );
    assert!(
        !is_pending(&resolver, request_id.as_str())?,
        "the settle removes the entry it settled"
    );
    Ok(())
}

/// WHEN the deadline passes after the caller's await was dropped, THEN THE
/// gate's task SHALL settle `TimedOut` and remove the entry.
#[tokio::test]
async fn test_hook_permission_resolver_spawned_gate_times_out_after_the_caller_is_dropped()
-> Result<()> {
    // -- Setup & Fixtures
    let permissions = ask_global_with_read_allowed_config()
        .with_decision_timeout(Some(Duration::from_millis(50)));
    let (resolver, bus) = make_interactive(permissions);
    let mut permission_rx = bus.dispositions().subscribe();
    let resolve_task = spawn_resolve(&resolver, &bus);
    let request_id = await_requested(&mut permission_rx).await?;

    // -- Exec
    resolve_task.abort();

    // -- Check
    let record = next_permission(&mut permission_rx).await?;
    match record {
        PermissionRecord::TimedOut {
            request_id: timed_out,
        } => assert_eq!(
            timed_out, request_id,
            "the timeout record must name the timed-out request"
        ),
        other => panic!("expected a TimedOut record, got {other:?}"),
    }
    assert!(
        !is_pending(&resolver, request_id.as_str())?,
        "the timeout removes the entry it settled"
    );
    Ok(())
}

/// WHEN a decision arrives first, THEN THE funnel SHALL publish one `Decided`
/// for it, the gate's task SHALL exit without a second beat, and the entry is
/// gone.
#[tokio::test]
async fn test_hook_permission_resolver_spawned_gate_hands_the_decision_to_the_funnel() -> Result<()>
{
    // -- Setup & Fixtures
    let (resolver, bus) = make_interactive(ask_global_with_read_allowed_config());
    let mut permission_rx = bus.dispositions().subscribe();
    let resolve_task = spawn_resolve(&resolver, &bus);
    let request_id = await_requested(&mut permission_rx).await?;

    // -- Exec
    submit_decision(
        &resolver,
        request_id.as_str(),
        ProtocolPermissionDecision::AllowOnce,
    );
    let decision = tokio::time::timeout(Duration::from_secs(2), resolve_task)
        .await
        .map_err(|_| "resolve never returned after the decision")?
        .map_err(|e| format!("resolve task panicked: {e:?}"))?;

    // -- Check
    assert_eq!(decision, PermissionDecision::Allow);
    let records = drain(&mut permission_rx);
    assert_eq!(
        records
            .iter()
            .filter(|record| matches!(record, PermissionRecord::Decided { .. }))
            .count(),
        1,
        "the submitted decision publishes exactly one Decided: {records:?}"
    );
    assert!(
        !records
            .iter()
            .any(|record| matches!(record, PermissionRecord::Cancelled { .. })),
        "the gate's task exits on the decision arm, so it adds no cancelled beat: {records:?}"
    );
    assert!(
        !is_pending(&resolver, request_id.as_str())?,
        "the submitter removed the entry it answered"
    );
    Ok(())
}

/// WHEN a cancel arrives after the decision settled the gate, THEN THE stream
/// SHALL gain no second terminal record — the gate's task is already gone.
#[tokio::test]
async fn test_hook_permission_resolver_spawned_gate_publishes_nothing_after_the_decision()
-> Result<()> {
    // -- Setup & Fixtures
    let (resolver, bus) = make_interactive(ask_global_with_read_allowed_config());
    let mut permission_rx = bus.dispositions().subscribe();
    let resolve_task = spawn_resolve(&resolver, &bus);
    let request_id = await_requested(&mut permission_rx).await?;
    submit_decision(
        &resolver,
        request_id.as_str(),
        ProtocolPermissionDecision::AllowOnce,
    );
    let _ = tokio::time::timeout(Duration::from_secs(2), resolve_task)
        .await
        .map_err(|_| "resolve never returned after the decision")?
        .map_err(|e| format!("resolve task panicked: {e:?}"))?;
    let _ = drain(&mut permission_rx);

    // -- Exec: the gate's task is gone, so this publish may find no receiver
    // at all; what matters is that it settles nothing.
    let _ = bus.cancel().request_cancel().await;
    tokio::time::sleep(Duration::from_millis(50)).await;

    // -- Check
    let records = drain(&mut permission_rx);
    assert!(
        records.is_empty(),
        "a cancel after the decision publishes nothing: {records:?}"
    );
    Ok(())
}

/// WHEN the stop and the drop race a thousand times across both orders, THEN
/// every iteration SHALL settle exactly one `Cancelled` and leave no entry.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_hook_permission_resolver_spawned_gate_settles_once_across_both_orders() -> Result<()>
{
    for iteration in 0..1000 {
        // -- Setup & Fixtures
        let (resolver, bus) = make_interactive(ask_global_with_read_allowed_config());
        let mut permission_rx = bus.dispositions().subscribe();
        let resolve_task = spawn_resolve(&resolver, &bus);
        let request_id = await_requested(&mut permission_rx).await?;

        // -- Exec: the stop lands, then the iteration's order decides which
        // await is abandoned first.
        bus.cancel()
            .request_cancel()
            .await
            .map_err(|e| format!("cancel must publish: {e}"))?;
        if iteration % 2 == 0 {
            // The wrapper's arm wins: the caller's future dies mid-poll.
            resolve_task.abort();
        } else {
            // The caller's own arm wins: it returns the denial while the gate's
            // task settles beside it.
            let _ = tokio::time::timeout(Duration::from_secs(2), resolve_task)
                .await
                .map_err(|_| format!("iteration {iteration}: resolve never returned"))?;
        }

        // -- Check
        assert_eq!(
            cancelled_id(next_permission(&mut permission_rx).await?)?,
            request_id.as_str(),
            "iteration {iteration}: the gate settles once"
        );
        assert!(
            !is_pending(&resolver, request_id.as_str())?,
            "iteration {iteration}: the settled gate leaves no entry"
        );
        assert!(
            drain(&mut permission_rx).is_empty(),
            "iteration {iteration}: one terminal record, never a second"
        );
    }
    Ok(())
}

// endregion: --- Tests
