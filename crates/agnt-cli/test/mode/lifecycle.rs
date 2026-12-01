//! The process-wide agent lifecycle: the Started/Shutdown pair and its drain.

use super::support::*;
use super::*;

#[tokio::test]
async fn test_mode_agent_lifecycle_start_publishes_started_with_mode() -> Result<()> {
    // -- Setup & Fixtures
    let agent_tx = AgentTx::new("agent", 16);
    let mut agent_rx = agent_tx.subscribe();
    let observers = vec![hanging_observer()];

    // -- Exec
    let lifecycle = AgentLifecycle::start(agent_tx, "tui", None, observers).await;
    let Ok(event) = agent_rx.try_recv() else {
        return Err("the agent channel must carry AgentEvent::Started".into());
    };
    lifecycle.shutdown("completed").await;
    let drained = lifecycle.drain().await;

    // -- Check
    match event {
        AgentEvent::Started { mode } => assert_eq!(mode, "tui"),
        other => return Err(format!("expected AgentEvent::Started, got {other:?}").into()),
    }
    assert_eq!(drained, 1, "one observer subscribed by the surface");
    Ok(())
}

#[tokio::test]
async fn test_mode_agent_lifecycle_shutdown_publishes_reason() -> Result<()> {
    // -- Setup & Fixtures
    let agent_tx = AgentTx::new("agent", 16);
    let mut agent_rx = agent_tx.subscribe();

    // -- Exec
    let lifecycle = AgentLifecycle::start(agent_tx, "stderr", None, Vec::new()).await;
    lifecycle.shutdown("error").await;
    let drained = lifecycle.drain().await;

    // -- Check
    assert_eq!(drained, 0, "no observer subscribed");
    let mut reasons = Vec::new();
    while let Ok(event) = agent_rx.try_recv() {
        if let AgentEvent::Shutdown { reason } = event {
            reasons.push(reason);
        }
    }
    assert_eq!(
        reasons,
        vec!["error".to_string()],
        "the shutdown reason must reach the agent channel"
    );
    Ok(())
}

#[test]
fn test_mode_shutdown_reason_maps_ok_and_err() -> Result<()> {
    // -- Setup & Fixtures
    let ok: crate::error::Result<Value> = Ok(Value::nothing(Span::unknown()));
    let err: crate::error::Result<Value> = Err(crate::error::Error::Custom("nope".to_string()));

    // -- Exec & Check
    assert_eq!(shutdown_reason(&ok, "completed"), "completed");
    assert_eq!(shutdown_reason(&ok, "shutdown"), "shutdown");
    assert_eq!(shutdown_reason(&err, "completed"), "error");
    assert_eq!(shutdown_reason(&err, "shutdown"), "error");
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn test_mode_agent_lifecycle_drain_budget_is_shared_across_observers() -> Result<()> {
    // -- Setup & Fixtures
    let agent_tx = AgentTx::new("agent", 16);
    let observers = vec![hanging_observer(), hanging_observer()];
    let budget = agnt_runtime::plugin::PLUGIN_DRAIN_TIMEOUT;

    // -- Exec
    let lifecycle = AgentLifecycle::start(agent_tx, "tui", None, observers).await;
    lifecycle.shutdown("completed").await;
    let started = tokio::time::Instant::now();
    let drained = lifecycle.drain().await;
    let waited = started.elapsed();

    // -- Check
    assert_eq!(drained, 2, "one observer per subscription");
    assert!(
        waited <= budget,
        "one drain shares one deadline across its observers; waited {waited:?}, budget {budget:?}"
    );
    Ok(())
}

#[tokio::test]
async fn test_mode_run_with_agent_lifecycle_shuts_down_on_early_body_error() -> Result<()> {
    // -- Setup & Fixtures
    let agent_tx = AgentTx::new("agent", 16);
    let mut agent_rx = agent_tx.subscribe();
    let lifecycle = AgentLifecycle::start(agent_tx, "tui", None, Vec::new()).await;

    // -- Exec
    let result: crate::error::Result<Value> =
        run_with_agent_lifecycle(lifecycle, "completed", || async {
            Err(crate::error::Error::Custom(
                "renderer init failed".to_string(),
            ))
        })
        .await;

    // -- Check
    assert!(result.is_err(), "the body error must reach the caller");
    let mut reasons = Vec::new();
    while let Ok(event) = agent_rx.try_recv() {
        if let AgentEvent::Shutdown { reason } = event {
            reasons.push(reason);
        }
    }
    assert_eq!(
        reasons,
        vec!["error".to_string()],
        "an early body failure must still publish AgentEvent::Shutdown"
    );
    Ok(())
}
