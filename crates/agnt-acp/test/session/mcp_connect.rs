//! The session's background MCP connect: `session/new` answers before the batch
//! lands, and the first prompt folds the batch in before its turn.

use agnt_runtime::config::Config;
use agnt_runtime::conversation::builder::{AgentRuntimeBuilder, McpConnectError};
use agnt_runtime::protocol::McpManagement;
use agnt_runtime::tools::mcp::config::{McpAuthConfig, McpServerConfig, McpTransportType};
use agnt_runtime::tools::mcp::runtime::McpRuntime;

use super::*;

/// A server whose connect fails at once: stdio with no command. No process is
/// spawned and nothing reaches the network.
fn unconnectable(name: &str) -> McpServerConfig {
    McpServerConfig {
        name: name.to_string(),
        transport: McpTransportType::Stdio,
        enabled: true,
        url: None,
        headers: HashMap::new(),
        auth: McpAuthConfig::None,
        command: None,
        cwd: None,
        args: Vec::new(),
        env: HashMap::new(),
    }
}

/// The batch an all-failing connect leaves: one failure row naming the server.
async fn failed_batch(name: &str) -> Result<McpRuntime> {
    let cwd = std::env::temp_dir();
    let builder = AgentRuntimeBuilder::new(
        &Config::default(),
        cwd.clone(),
        cwd,
        agnt_runtime::bus::Bus::default(),
    );
    let mcp = builder
        .connect_mcp(&[unconnectable(name)], None)
        .await
        .map_err(|e| match e {
            McpConnectError::Connect(msg) | McpConnectError::Registry(msg) => {
                format!("the connect must still leave a batch: {msg}")
            }
        })?;
    mcp.runtime
        .ok_or_else(|| "the connect must still leave a batch".into())
}

/// A manager whose session builder handles `rx` back as the pending connect and
/// scripts `turns` streaming turns.
async fn manager_with_connect(
    dir: &Path,
    rx: McpConnect,
    turns: usize,
) -> Result<AcpSessionManager<MockRuntimeBuilder>> {
    manager_with_builder(
        dir,
        MockRuntimeBuilder::default()
            .with_stream_turns(turns)
            .with_mcp_connect(rx),
    )
    .await
}

/// IF an ACP session opens, THEN `session/new` SHALL answer while the connect
/// batch is still undelivered.
#[tokio::test]
async fn test_session_mcp_connect_new_session_returns_with_the_connect_pending() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cwd = session_cwd(temp.path(), "session-cwd")?;
    let (tx, rx) = tokio::sync::mpsc::channel::<McpRuntime>(1);
    let manager = manager_with_builder(
        temp.path(),
        MockRuntimeBuilder::default().with_mcp_connect(rx),
    )
    .await?;

    // -- Exec
    let session_id = manager.new_session(cwd, Vec::new()).await?;

    // -- Check: the session is live while the sender still holds the batch, and
    // the channel is open because the session kept its receiving end.
    assert!(
        manager.get_session(&session_id).is_some(),
        "session/new must answer before the connect batch lands"
    );
    assert!(
        !tx.is_closed(),
        "the session must hold the connect's receiving end"
    );
    Ok(())
}

/// WHEN the first prompt runs, THEN the settle SHALL take the batch first: the
/// turn never starts ahead of it.
#[tokio::test]
async fn test_session_mcp_connect_prompt_waits_for_the_batch_before_the_turn() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cwd = session_cwd(temp.path(), "session-cwd")?;
    let (tx, rx) = tokio::sync::mpsc::channel::<McpRuntime>(1);
    let manager = manager_with_connect(temp.path(), rx, 1).await?;
    let session_id = manager.new_session(cwd, Vec::new()).await?;
    let sink = RecordingSink::default();
    let batch = failed_batch("k8s").await?;

    // -- Exec
    let mut prompt = Box::pin(manager.prompt(&session_id, "hello".to_string(), &sink));
    let early = tokio::time::timeout(Duration::from_millis(50), &mut prompt).await;

    // -- Check: the prompt is parked in the settle while the batch is in flight.
    assert!(
        early.is_err(),
        "the prompt must wait for the connect batch before its turn"
    );
    tx.send(batch)
        .await
        .map_err(|e| format!("the batch must reach the settle: {e}"))?;
    let stop = prompt.await?;
    assert_eq!(
        stop,
        StopReason::EndTurn,
        "the turn must run once the batch lands"
    );
    Ok(())
}

/// IF the connect fails for every server, THEN the batch SHALL attach nothing,
/// record why each server is down, and the session SHALL still answer prompts.
#[tokio::test]
async fn test_session_mcp_connect_all_failed_batch_leaves_no_tools_and_the_session_runs()
-> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cwd = session_cwd(temp.path(), "session-cwd")?;
    let (tx, rx) = tokio::sync::mpsc::channel::<McpRuntime>(1);
    let manager = manager_with_connect(temp.path(), rx, 1).await?;
    let session_id = manager.new_session(cwd, Vec::new()).await?;
    let sink = RecordingSink::default();
    let batch = failed_batch("k8s").await?;
    tx.send(batch)
        .await
        .map_err(|e| format!("the batch must reach the settle: {e}"))?;

    // -- Exec
    let stop = manager
        .prompt(&session_id, "hello".to_string(), &sink)
        .await?;

    // -- Check
    assert_eq!(
        stop,
        StopReason::EndTurn,
        "a failed connect must not stop the session from answering"
    );
    let runtime = manager
        .get_session(&session_id)
        .ok_or("session must exist")?
        .runtime()
        .clone();
    let guard = runtime.lock().await;
    assert!(
        guard.visible_tool_definitions().is_empty(),
        "a failed batch must attach no tool"
    );
    assert!(
        guard.mcp_failure_reason("k8s").is_some(),
        "the batch must record why the server is down"
    );
    Ok(())
}

/// IF a second prompt runs after the first, THEN the settle SHALL be a no-op:
/// the receiver is consumed exactly once.
#[tokio::test]
async fn test_session_mcp_connect_second_prompt_does_not_wait_again() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cwd = session_cwd(temp.path(), "session-cwd")?;
    let (tx, rx) = tokio::sync::mpsc::channel::<McpRuntime>(1);
    let manager = manager_with_connect(temp.path(), rx, 2).await?;
    let session_id = manager.new_session(cwd, Vec::new()).await?;
    let sink = RecordingSink::default();
    let batch = failed_batch("k8s").await?;
    tx.send(batch)
        .await
        .map_err(|e| format!("the batch must reach the settle: {e}"))?;
    let _ = manager
        .prompt(&session_id, "hello".to_string(), &sink)
        .await?;

    // -- Exec: the sender is still open and empty, so a second settle would park
    // the turn forever.
    let stop = tokio::time::timeout(
        Duration::from_secs(5),
        manager.prompt(&session_id, "again".to_string(), &sink),
    )
    .await
    .map_err(|_| "the second prompt must not wait for a connect that already settled")??;

    // -- Check
    assert_eq!(
        stop,
        StopReason::EndTurn,
        "the second turn must run without a second settle"
    );
    drop(tx);
    Ok(())
}
