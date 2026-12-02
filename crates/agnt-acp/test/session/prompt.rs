use super::*;

// ---------------------------------------------------------------------------
// Turn-start emission
// ---------------------------------------------------------------------------

/// Drain every event currently buffered on the lifecycle concern.
fn take_turn_events(rx: &mut LifecycleRx) -> Vec<LifecycleEvent> {
    let mut events = Vec::new();
    while let Ok(event) = rx.try_recv() {
        events.push(event);
    }
    events
}

#[tokio::test]
async fn test_session_manager_prompt_publishes_turn_started() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let manager = manager(temp.path()).await?;
    let cwd = session_cwd(temp.path(), "session-cwd")?;
    let session_id = manager.new_session(cwd, Vec::new()).await?;
    let sink = RecordingSink::default();
    // Subscribe before the turn runs: a broadcast channel does not buffer for
    // later subscribers.
    let mut turn_rx = manager
        .get_session(&session_id)
        .ok_or("session must exist")?
        .channels()
        .lifecycle
        .subscribe();

    // -- Exec
    let _ = manager
        .prompt(&session_id, "hello".to_string(), &sink)
        .await?;

    // -- Check
    let started: Vec<(String, Option<String>)> = take_turn_events(&mut turn_rx)
        .into_iter()
        .filter_map(|event| match event {
            LifecycleEvent::TurnStarted { prompt, task_id } => Some((prompt, task_id)),
            _ => None,
        })
        .collect();
    assert_eq!(
        started,
        vec![("hello".to_string(), None)],
        "one ACP prompt turn must publish exactly one Started with the prompt and no attribution"
    );
    Ok(())
}

#[tokio::test]
async fn test_session_manager_prompt_publishes_turn_started_before_completed() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let manager = manager(temp.path()).await?;
    let cwd = session_cwd(temp.path(), "session-cwd")?;
    let session_id = manager.new_session(cwd, Vec::new()).await?;
    let sink = RecordingSink::default();
    let mut turn_rx = manager
        .get_session(&session_id)
        .ok_or("session must exist")?
        .channels()
        .lifecycle
        .subscribe();

    // -- Exec
    let _ = manager
        .prompt(&session_id, "hello".to_string(), &sink)
        .await?;

    // -- Check: the turn's start and its completion both ride the lifecycle
    // concern — `TurnStarted` opens the turn, `TurnCompleted` closes it.
    let events = take_turn_events(&mut turn_rx);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, LifecycleEvent::TurnStarted { .. })),
        "the turn must publish Started on the turn channel; got: {events:?}"
    );
    let completed = events
        .iter()
        .filter(|event| matches!(event, LifecycleEvent::TurnCompleted { .. }))
        .count();
    assert_eq!(
        completed, 1,
        "the turn must publish exactly one TurnCompleted; got: {events:?}"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Concurrent prompt + cancel
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_session_manager_cancel_during_prompt_returns_cancelled() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let manager = manager(temp.path()).await?;
    let cwd = session_cwd(temp.path(), "session-cwd")?;
    let session_id = manager.new_session(cwd, Vec::new()).await?;
    let sink = RecordingSink::default();

    // Park the turn on the session's runtime lock: the prompt is then in flight
    // but has not started its turn, which is the state a real turn spends its
    // whole life in.
    let runtime = Arc::clone(
        manager
            .get_session(&session_id)
            .ok_or("session must exist")?
            .runtime(),
    );
    let guard = runtime.lock().await;

    // -- Exec
    let prompt = manager.prompt(&session_id, "hello".to_string(), &sink);
    tokio::pin!(prompt);
    let parked = tokio::time::timeout(Duration::from_millis(50), &mut prompt).await;
    let cancel = manager.cancel(&session_id).await;
    drop(guard);
    let stop_reason = prompt.await?;

    // -- Check
    assert!(
        parked.is_err(),
        "the prompt must park on the runtime lock while the turn is in flight"
    );
    assert!(
        cancel.is_ok(),
        "cancel must complete while the turn holds the runtime lock"
    );
    assert_eq!(stop_reason, StopReason::Cancelled);
    Ok(())
}

// ---------------------------------------------------------------------------
// Prompt permission bridge
// ---------------------------------------------------------------------------

/// WHEN an ACP turn ends with a permission request still waiting, THEN THE
/// runtime's turn-scoped gate guard SHALL settle it — one `Cancelled` on the
/// stream, the entry gone — before the bridge's own deny runs.
///
/// The map is the bridge's, so this also pins that `prompt()` hands the bridge
/// the runtime's map: the guard drains the very map the bridge would deny.
#[tokio::test]
async fn test_session_manager_prompt_turn_settles_a_pending_gate_before_the_bridge_deny()
-> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let manager = manager(temp.path()).await?;
    let cwd = session_cwd(temp.path(), "session-cwd")?;
    let session_id = manager.new_session(cwd, Vec::new()).await?;
    let sink = RecordingSink::default();

    // Register a decision in the runtime's pending map. The turn that
    // `prompt()` runs must settle this same map when it ends.
    let session = manager
        .get_session(&session_id)
        .ok_or("session must exist")?;
    let mut permission_rx = session.channels().dispositions.subscribe();
    let pending = {
        let runtime = session.runtime().lock().await;
        runtime
            .interactive_pending_arc()
            .ok_or("the ACP runtime must install the interactive pending map")?
    };
    let (tx, rx) = OneshotTx::<PermissionDecision>::channel("test-permission");
    pending
        .lock()
        .map_err(|_| "pending map must not be poisoned")?
        .insert("req-1".to_string(), tx);

    // -- Exec
    let _ = manager
        .prompt(&session_id, "hello".to_string(), &sink)
        .await;
    let settled = tokio::time::timeout(Duration::from_secs(5), rx)
        .await
        .map_err(|_| "the wait must end with the turn")?;

    // -- Check
    assert!(
        settled.is_err(),
        "the guard settles the gate as cancelled, so no decision reaches the wait: {settled:?}"
    );
    assert!(
        pending
            .lock()
            .map_err(|_| "pending map must not be poisoned")?
            .is_empty(),
        "the turn's guard drained the entry the bridge would deny"
    );
    let cancelled: Vec<String> = std::iter::from_fn(|| permission_rx.try_recv().ok())
        .filter_map(|record| match record {
            agnt_kernel::PermissionRecord::Cancelled { request_id, .. } => {
                Some(request_id.as_str().to_string())
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        cancelled,
        vec!["req-1".to_string()],
        "the settled gate publishes exactly one cancelled record"
    );
    Ok(())
}
