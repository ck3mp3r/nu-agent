use super::*;

use std::collections::HashMap;

use crate::config::{ModelConfig, PluginConfig, ProviderConfig};

// ---------------------------------------------------------------------------
// handle_incoming tests
// ---------------------------------------------------------------------------

#[tokio::test]
async fn switch_model_dispatches_when_idle() -> Result<()> {
    let mut h = Harness::new();
    let p = h.parts();
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );
    p.stage
        .handle_incoming(
            UiRequest::SwitchModel {
                spec: "test-model".to_string(),
            },
            &mut ctx,
        )
        .await;

    let cmd = recv_command(p.worker_rx).ok_or("command should be dispatched")?;
    match cmd {
        WorkerCommand::HandleUiRequest { request, .. } => {
            assert!(matches!(request, UiRequest::SwitchModel { spec } if spec == "test-model"));
        }
        _ => panic!("expected HandleUiRequest, got unexpected variant"),
    }
    assert!(
        take_warnings(p.narration_rx).is_empty(),
        "an immediate switch warns nothing"
    );
    assert!(p.stage.has_blocking_pending());
    Ok(())
}

#[tokio::test]
async fn switch_model_queues_when_worker_active() {
    let mut h = Harness::new();
    let p = h.parts();
    p.ctx_state.worker_active = true;
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );
    p.stage
        .handle_incoming(
            UiRequest::SwitchModel {
                spec: "test-model".to_string(),
            },
            &mut ctx,
        )
        .await;

    assert!(
        recv_command(p.worker_rx).is_none(),
        "no command should be dispatched"
    );
    assert_eq!(
        take_warnings(p.narration_rx),
        vec!["model switch applies after the current turn finishes"],
        "a deferred model switch warns exactly once"
    );
    assert!(!p.stage.has_blocking_pending());
}

#[tokio::test]
async fn switch_agent_dispatches_when_idle() -> Result<()> {
    let mut h = Harness::new();
    let p = h.parts();
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );
    p.stage
        .handle_incoming(
            UiRequest::SwitchAgent {
                name: "research-agent".to_string(),
            },
            &mut ctx,
        )
        .await;

    let cmd = recv_command(p.worker_rx).ok_or("command should be dispatched")?;
    match cmd {
        WorkerCommand::HandleUiRequest { request, .. } => {
            assert!(matches!(request, UiRequest::SwitchAgent { name } if name == "research-agent"));
        }
        _ => panic!("expected HandleUiRequest, got unexpected variant"),
    }
    assert!(
        take_warnings(p.narration_rx).is_empty(),
        "an immediate switch warns nothing"
    );
    assert!(p.stage.has_blocking_pending());
    Ok(())
}

#[tokio::test]
async fn switch_agent_queues_when_worker_active() {
    let mut h = Harness::new();
    let p = h.parts();
    p.ctx_state.worker_active = true;
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );
    p.stage
        .handle_incoming(
            UiRequest::SwitchAgent {
                name: "research-agent".to_string(),
            },
            &mut ctx,
        )
        .await;

    assert!(
        recv_command(p.worker_rx).is_none(),
        "no command should be dispatched"
    );
    assert_eq!(
        take_warnings(p.narration_rx),
        vec!["agent switch applies after the current turn finishes"],
        "a deferred agent switch warns exactly once"
    );
}

#[tokio::test]
async fn switch_session_dispatches_when_idle() -> Result<()> {
    let mut h = Harness::new();
    let p = h.parts();
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );
    p.stage
        .handle_incoming(
            UiRequest::SwitchSession {
                id: "session-1".to_string(),
            },
            &mut ctx,
        )
        .await;

    let cmd = recv_command(p.worker_rx).ok_or("command should be dispatched")?;
    match cmd {
        WorkerCommand::HandleUiRequest { request, .. } => {
            assert!(matches!(request, UiRequest::SwitchSession { id } if id == "session-1"));
        }
        _ => panic!("expected HandleUiRequest, got unexpected variant"),
    }
    assert!(p.stage.has_blocking_pending());
    Ok(())
}

#[tokio::test]
async fn switch_session_rejects_when_worker_active() {
    let mut h = Harness::new();
    let p = h.parts();
    p.ctx_state.worker_active = true;
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );
    p.stage
        .handle_incoming(
            UiRequest::SwitchSession {
                id: "session-1".to_string(),
            },
            &mut ctx,
        )
        .await;

    assert!(
        recv_command(p.worker_rx).is_none(),
        "no command should be dispatched"
    );
    let warnings = take_warnings(p.narration_rx);
    assert!(
        warnings
            .iter()
            .any(|w| w == "Cannot switch session while worker is active")
    );
}

#[tokio::test]
async fn switch_session_ignored_when_blocking_pending() {
    let mut h = Harness::new();
    let p = h.parts();
    // First dispatch a model switch to occupy pending_blocking.
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );
    p.stage
        .handle_incoming(
            UiRequest::SwitchModel {
                spec: "test-model".to_string(),
            },
            &mut ctx,
        )
        .await;
    let _ = recv_command(p.worker_rx);

    // Now try a session switch — should be ignored silently.
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );
    p.stage
        .handle_incoming(
            UiRequest::SwitchSession {
                id: "session-1".to_string(),
            },
            &mut ctx,
        )
        .await;

    assert!(
        recv_command(p.worker_rx).is_none(),
        "no command should be dispatched"
    );
    assert!(
        take_warnings(p.narration_rx).is_empty(),
        "no warnings should be emitted"
    );
}

#[tokio::test]
async fn toggle_mcp_dispatches_immediately() -> Result<()> {
    let mut h = Harness::new();
    let p = h.parts();
    p.ctx_state.worker_active = true; // MCP toggle works even when worker is active
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );
    p.stage
        .handle_incoming(
            UiRequest::ToggleMcp {
                server: "test-server".to_string(),
                enable: true,
            },
            &mut ctx,
        )
        .await;

    let cmd = recv_command(p.worker_rx).ok_or("command should be dispatched")?;
    match cmd {
        WorkerCommand::HandleUiRequest { request, .. } => {
            assert!(
                matches!(request, UiRequest::ToggleMcp { server, enable } if server == "test-server" && enable)
            );
        }
        _ => panic!("expected HandleUiRequest, got unexpected variant"),
    }
    assert!(p.stage.has_pending());
    Ok(())
}

// ---------------------------------------------------------------------------
// Model picker refresh
// ---------------------------------------------------------------------------

/// A configuration holding one provider block and one configured model: the
/// catalog derives one row from it.
fn model_config() -> PluginConfig {
    PluginConfig {
        providers: HashMap::from([(
            "ollama".to_string(),
            ProviderConfig {
                models: HashMap::from([("llama3".to_string(), ModelConfig::default())]),
                ..ProviderConfig::default()
            },
        )]),
        ..PluginConfig::default()
    }
}

/// WHEN the model picker refreshes, THE ui-request stage SHALL answer the hand
/// with the catalog reader's rows AND SHALL send no worker command.
#[tokio::test]
async fn test_model_picker_refresh_serves_on_the_hand() -> Result<()> {
    // -- Setup & Fixtures
    let mut h = Harness::new();
    let p = h.parts();
    p.ctx_state.catalog =
        PickerCatalog::default().with_startup_config(Some(Arc::new(model_config())));
    let (hand_tx, mut hand_rx) = mpsc::channel(4);
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );

    // -- Exec
    p.stage
        .handle_incoming(
            UiRequest::RefreshModelPicker {
                reply: Some(hand_tx),
            },
            &mut ctx,
        )
        .await;

    // -- Check
    let rows = hand_rx
        .try_recv()
        .map_err(|_| "the model picker must answer on its reply hand")?;
    let identities: Vec<&str> = rows.iter().map(|row| row.identity.as_str()).collect();
    assert_eq!(
        identities,
        vec!["ollama/llama3"],
        "the hand carries the catalog reader's rows"
    );
    assert!(
        recv_command(p.worker_rx).is_none(),
        "a model picker refresh must send no worker command"
    );
    Ok(())
}

/// WHEN the reply hand is absent, THE ui-request stage SHALL publish nothing
/// and SHALL dispatch nothing.
#[tokio::test]
async fn test_model_picker_refresh_drops_null_hand() -> Result<()> {
    // -- Setup & Fixtures
    let mut h = Harness::new();
    let p = h.parts();
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );

    // -- Exec
    p.stage
        .handle_incoming(UiRequest::RefreshModelPicker { reply: None }, &mut ctx)
        .await;

    // -- Check
    assert!(
        recv_command(p.worker_rx).is_none(),
        "a handless refresh sends no worker command"
    );
    assert!(
        recv_blocking(p.blocking_rx).is_none(),
        "a handless refresh answers nothing on the blocking lane"
    );
    assert!(
        recv_concurrent(p.concurrent_rx).is_none(),
        "a handless refresh answers nothing on the concurrent lane"
    );
    assert!(
        take_warnings(p.narration_rx).is_empty(),
        "a handless refresh publishes nothing"
    );
    Ok(())
}

/// THE UiRequest::kind function SHALL name the model picker refresh.
#[test]
fn test_ui_request_model_picker_kind_label() {
    let label = UiRequest::RefreshModelPicker { reply: None }.kind();
    assert_eq!(label, "model picker refresh");
}
