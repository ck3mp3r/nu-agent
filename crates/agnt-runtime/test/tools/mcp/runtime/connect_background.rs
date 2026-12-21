//! The background MCP connect: the spawn seam and the one place its batch lands.

use super::*;

use crate::protocol::McpManagement;
use crate::tools::mcp::runtime::{
    McpRuntime, failed_connect_batch, settle_mcp_connect, spawn_mcp_connect,
};

use tokio::sync::mpsc;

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

/// A runtime that records the batches its attach seam receives.
#[derive(Default)]
struct RecordingRuntime {
    attached: Vec<usize>,
    refuse: bool,
}

impl McpManagement for RecordingRuntime {
    fn attach_mcp_connect_batch(&mut self, batch: McpRuntime) -> core::result::Result<(), String> {
        if self.refuse {
            return Err("conflicting raw MCP tool mapping".to_string());
        }
        self.attached.push(batch.discovered_tools().len());
        Ok(())
    }
}

/// IF the config lists no MCP server, THEN the spawn seam SHALL spawn no
/// connect at all.
#[test]
fn spawn_mcp_connect_empty_config_spawns_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let handle = crate::types::ToolServer::new().run();

    // -- Exec
    let connect = spawn_mcp_connect(&handle, &[], None, 4096, None);

    // -- Check
    assert!(
        connect.is_none(),
        "a config with no server must spawn nothing"
    );
    Ok(())
}

/// IF every server's handshake fails, THEN the connect SHALL still leave a
/// batch for the attach: nothing about a failed connect stops the run.
#[tokio::test]
async fn spawn_mcp_connect_failed_servers_leave_a_batch() -> Result<()> {
    // -- Setup & Fixtures
    let handle = crate::types::ToolServer::new().run();
    let servers = vec![unconnectable("k8s")];

    // -- Exec
    let mut connect = spawn_mcp_connect(&handle, &servers, None, 4096, None)
        .ok_or("a configured server must spawn a connect")?;
    let batch = connect
        .recv()
        .await
        .ok_or("the connect must leave a batch, not nothing")?;

    // -- Check: the batch carries no tools and no session, so the session
    // composes around it.
    assert!(
        batch.discovered_tools().is_empty(),
        "a failed server exposes no tool"
    );
    assert!(
        !batch.has_sessions(),
        "a failed server leaves no session behind"
    );
    Ok(())
}

/// WHEN the caller waits for the connect, THEN the attach SHALL happen only
/// after the batch lands: the first turn never runs ahead of it.
#[tokio::test]
async fn settle_mcp_connect_waits_for_the_batch_then_attaches() -> Result<()> {
    // -- Setup & Fixtures
    let (tx, rx) = mpsc::channel::<McpRuntime>(1);
    let mut runtime = RecordingRuntime::default();
    let settle = tokio::spawn(async move {
        settle_mcp_connect(&mut runtime, Some(rx)).await;
        runtime
    });

    // -- Exec: the batch has not arrived, so the settle has not attached.
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert!(
        !settle.is_finished(),
        "the settle must wait for the connect"
    );

    tx.send(failed_connect_batch(
        &[unconnectable("k8s")],
        "connect timed out",
    ))
    .await
    .map_err(|e| format!("the batch must reach the settle: {e}"))?;

    // -- Check
    let runtime = settle.await?;
    assert_eq!(runtime.attached, vec![0], "the batch must attach once");
    Ok(())
}

/// IF the batch cannot attach, THEN the run SHALL continue: the failure is
/// logged, never fatal.
#[tokio::test]
async fn settle_mcp_connect_survives_an_attach_error() -> Result<()> {
    // -- Setup & Fixtures
    let (tx, rx) = mpsc::channel::<McpRuntime>(1);
    let mut runtime = RecordingRuntime {
        refuse: true,
        ..Default::default()
    };
    tx.send(failed_connect_batch(
        &[unconnectable("k8s")],
        "connect timed out",
    ))
    .await
    .map_err(|e| format!("the batch must reach the settle: {e}"))?;

    // -- Exec
    settle_mcp_connect(&mut runtime, Some(rx)).await;

    // -- Check: the refused batch attached nothing and the run goes on.
    assert!(runtime.attached.is_empty());
    Ok(())
}

/// The tool names an assembly registers, in order.
async fn assembled_tool_names(
    builder: &crate::conversation::builder::AgentRuntimeBuilder,
    mcp: &crate::conversation::builder::McpAssembly,
) -> Result<Vec<String>> {
    let assembly = builder
        .assemble(
            mcp,
            &crate::tools::closure::ClosureRegistry::default(),
            &crate::config::AgentsConfig::default(),
            Vec::new(),
        )
        .map_err(|e| format!("the assembly should succeed: {e}"))?;
    Ok(assembly
        .tool_definitions
        .iter()
        .map(|def| def.name.to_string())
        .collect())
}

/// IF the config lists no MCP server, THEN the deferred assembly SHALL be the
/// eager one: no connect spawned, no MCP runtime, no lifecycle row, and the same
/// tool definitions. A session with no server pays nothing for the deferral.
#[tokio::test]
async fn defer_mcp_empty_config_matches_the_eager_assembly() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cwd = temp.path().to_path_buf();
    let builder = crate::conversation::builder::AgentRuntimeBuilder::new(
        &crate::config::Config::default(),
        cwd.clone(),
        cwd,
        crate::bus::Bus::default(),
    );

    // -- Exec
    let eager = builder
        .connect_mcp(&[], None)
        .await
        .map_err(|_| "a connect of no server cannot fail")?;
    let deferred = builder.defer_mcp(&[], None);
    let eager_names = assembled_tool_names(&builder, &eager).await?;
    let deferred_names = assembled_tool_names(&builder, &deferred).await?;

    // -- Check
    assert!(
        deferred.connect.is_none(),
        "a config with no server spawns no connect"
    );
    assert_eq!(
        deferred.runtime.is_some(),
        eager.runtime.is_some(),
        "the deferred session carries the MCP runtime the eager one does"
    );
    assert_eq!(
        deferred.lifecycle_projection, eager.lifecycle_projection,
        "no configured server means no lifecycle row on either path"
    );
    assert_eq!(
        deferred_names, eager_names,
        "the assembled tool definitions must be the eager ones"
    );
    Ok(())
}
