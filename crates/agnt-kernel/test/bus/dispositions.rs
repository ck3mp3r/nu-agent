//! Dispositions-contract tests: never dropped, ordered, zero retention.
//!
//! The gate lifecycle beats ride a strict fan-out: every subscriber attached
//! before a publish observes it, in publication order, with no ceiling; and a
//! publish nobody is attached for is returned to the publisher rather than
//! retained — replay is the session store's business, not the lane's.

use crate::bus::{Dispositions, PublishError, ReceiveError, StrictSubscription};
use crate::{PermissionRecord, RequestId};

use crate::test_support::Result;

/// WHEN two subscribers are attached before the publishes, THEN both SHALL
/// observe every record, in publication order.
#[tokio::test]
async fn test_bus_dispositions_publish_reaches_every_subscriber_in_order() -> Result<()> {
    // -- Setup & Fixtures
    let dispositions = Dispositions::new();
    let mut first = dispositions.subscribe();
    let mut second = dispositions.subscribe();
    let ids = [
        "perm-0000000000000001",
        "perm-0000000000000002",
        "perm-0000000000000003",
    ];

    // -- Exec
    for id in ids {
        dispositions
            .publish(timed_out(id))
            .map_err(|e| format!("a subscribed lane must accept the publish: {e:?}"))?;
    }
    drop(dispositions);

    // -- Check
    let expected: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
    assert_eq!(
        drain_ids(&mut first).await,
        expected,
        "the first subscriber observes every record in publication order"
    );
    assert_eq!(
        drain_ids(&mut second).await,
        expected,
        "the second subscriber observes the same records, in the same order"
    );
    Ok(())
}

/// WHEN a subscriber attaches after a publish, THEN it SHALL NOT receive that
/// publish: the lane retains nothing.
#[tokio::test]
async fn test_bus_dispositions_late_subscriber_sees_no_earlier_publish() -> Result<()> {
    // -- Setup & Fixtures
    let dispositions = Dispositions::new();
    let mut early = dispositions.subscribe();

    // -- Exec: one publish lands before the late subscriber exists, one after.
    dispositions
        .publish(timed_out("perm-0000000000000011"))
        .map_err(|e| format!("the early subscriber must be enough: {e:?}"))?;
    let mut late = dispositions.subscribe();
    dispositions
        .publish(timed_out("perm-0000000000000012"))
        .map_err(|e| format!("both subscribers must be enough: {e:?}"))?;
    drop(dispositions);

    // -- Check
    assert_eq!(
        drain_ids(&mut early).await,
        vec![
            "perm-0000000000000011".to_string(),
            "perm-0000000000000012".to_string()
        ],
        "the early subscriber sees both publishes"
    );
    assert_eq!(
        drain_ids(&mut late).await,
        vec!["perm-0000000000000012".to_string()],
        "zero retention: a subscriber attached after a publish never sees it"
    );
    Ok(())
}

/// WHEN a gate's beats publish in sequence, THEN the lane SHALL deliver them in
/// that sequence, whatever their variants.
#[tokio::test]
async fn test_bus_dispositions_preserve_publication_order_across_variants() -> Result<()> {
    // -- Setup & Fixtures
    let dispositions = Dispositions::new();
    let mut rx = dispositions.subscribe();

    // -- Exec: one gate's whole life, then a second gate's request.
    for record in [
        requested("perm-0000000000000021"),
        decided("perm-0000000000000021"),
        cancelled("perm-0000000000000021"),
        requested("perm-0000000000000022"),
    ] {
        dispositions
            .publish(record)
            .map_err(|e| format!("the lane must accept every variant: {e:?}"))?;
    }
    drop(dispositions);

    // -- Check
    assert_eq!(
        drain_kinds(&mut rx).await,
        vec![
            "requested:perm-0000000000000021",
            "decided:perm-0000000000000021",
            "cancelled:perm-0000000000000021",
            "requested:perm-0000000000000022",
        ],
        "each gate's beats arrive in the order the publisher wrote them"
    );
    Ok(())
}

/// WHEN a publish lands with no subscriber attached, THEN the lane SHALL return
/// it to the publisher and SHALL NOT retain it for a later subscriber.
#[tokio::test]
async fn test_bus_dispositions_publish_without_a_subscriber_is_returned() -> Result<()> {
    // -- Setup & Fixtures
    let dispositions = Dispositions::new();

    // -- Exec: nobody is attached for the first publish.
    let refused = dispositions.publish(timed_out("perm-0000000000000031"));

    // -- Check: the record comes back to the publisher, and is not replayed.
    assert_eq!(
        refused,
        Err(PublishError::NoSubscribers),
        "an unattached publish is returned, not queued"
    );
    let mut late = dispositions.subscribe();
    dispositions
        .publish(timed_out("perm-0000000000000032"))
        .map_err(|e| format!("the late subscriber must be enough: {e:?}"))?;
    drop(dispositions);
    assert_eq!(
        drain_ids(&mut late).await,
        vec!["perm-0000000000000032".to_string()],
        "the refused record is gone: the late subscriber sees only what follows it"
    );
    Ok(())
}

// -- Test Support

/// A gate's opening beat, naming the request it opens.
fn requested(request_id: &str) -> PermissionRecord {
    PermissionRecord::Requested {
        request_id: RequestId::from_minted(request_id),
        call: crate::ToolCall::new("nu", crate::ToolSource::Builtin, "{}"),
        rule_identity: "global:*".to_string(),
        scope: "global".to_string(),
        pattern: "*".to_string(),
        target_field: None,
        mode: None,
        summary: "{}".to_string(),
        shows_preview: false,
        preview: None,
    }
}

/// A gate's decision beat, naming the request it settles.
fn decided(request_id: &str) -> PermissionRecord {
    PermissionRecord::Decided {
        request_id: RequestId::from_minted(request_id),
        decision: crate::PermissionDecision::AllowOnce,
        rule_identity: "global:*".to_string(),
    }
}

/// A gate's cancel beat, naming the request it settles.
fn cancelled(request_id: &str) -> PermissionRecord {
    PermissionRecord::Cancelled {
        request_id: RequestId::from_minted(request_id),
        rule_identity: "global:*".to_string(),
    }
}

/// A gate's timeout beat, naming the request it settles.
fn timed_out(request_id: &str) -> PermissionRecord {
    PermissionRecord::TimedOut {
        request_id: RequestId::from_minted(request_id),
    }
}

/// The request ids the lane holds, in arrival order, until it closes.
async fn drain_ids(rx: &mut StrictSubscription<PermissionRecord>) -> Vec<String> {
    let mut ids = Vec::new();
    loop {
        match rx.recv().await {
            Ok(record) => ids.push(record_id(&record)),
            Err(ReceiveError::Closed) => return ids,
            Err(ReceiveError::Lagged(dropped)) => {
                panic!("a strict lane never lags: {dropped} dropped")
            }
        }
    }
}

/// Each record's variant and request id, in arrival order, until the lane
/// closes.
async fn drain_kinds(rx: &mut StrictSubscription<PermissionRecord>) -> Vec<String> {
    let mut kinds = Vec::new();
    loop {
        match rx.recv().await {
            Ok(record) => {
                let kind = match &record {
                    PermissionRecord::Requested { .. } => "requested",
                    PermissionRecord::Decided { .. } => "decided",
                    PermissionRecord::TimedOut { .. } => "timedout",
                    PermissionRecord::Ignored { .. } => "ignored",
                    PermissionRecord::Cancelled { .. } => "cancelled",
                    PermissionRecord::AutoResolved { .. } => "autoresolved",
                };
                kinds.push(format!("{kind}:{}", record_id(&record)));
            }
            Err(ReceiveError::Closed) => return kinds,
            Err(ReceiveError::Lagged(dropped)) => {
                panic!("a strict lane never lags: {dropped} dropped")
            }
        }
    }
}

/// The request id a settling record names.
fn record_id(record: &PermissionRecord) -> String {
    match record {
        PermissionRecord::Requested { request_id, .. }
        | PermissionRecord::Decided { request_id, .. }
        | PermissionRecord::TimedOut { request_id }
        | PermissionRecord::Ignored { request_id, .. }
        | PermissionRecord::Cancelled { request_id, .. } => request_id.as_str().to_string(),
        PermissionRecord::AutoResolved { .. } => {
            panic!("an auto-resolved record names no request: {record:?}")
        }
    }
}
