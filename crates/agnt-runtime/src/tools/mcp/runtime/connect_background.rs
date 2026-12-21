//! The background MCP connect seam: the connect runs off the startup path and
//! leaves its batch on a one-slot channel, so the session composes at once and
//! the batch joins the runtime before the first turn.

use std::sync::Arc;

use crate::config::vault::Vault;
use crate::protocol::McpManagement;
use crate::tools::mcp::config::McpServerConfig;
use crate::types::ToolServerHandle;

use super::CONNECT_DEADLINE;
use super::McpRuntime;
use super::connect_servers;
use super::failed_connect_batch;

// region:    --- Constants

/// Capacity of the channel the background connect leaves its batch on: one
/// connect per session, one batch.
const MCP_CONNECT_CAPACITY: usize = 1;

// endregion: --- Constants

// region:    --- Functions

/// Spawn the MCP connect off the startup path and hand back the channel its
/// batch arrives on. `None` when the config lists no server: nothing is
/// spawned and the session carries no MCP state.
pub(crate) fn spawn_mcp_connect(
    tool_server_handle: &ToolServerHandle,
    servers: &[McpServerConfig],
    caller_cwd: Option<&std::path::Path>,
    max_tool_result_bytes: usize,
    vault: Option<&Arc<Vault>>,
) -> Option<tokio::sync::mpsc::Receiver<McpRuntime>> {
    if servers.is_empty() {
        return None;
    }

    let handle = tool_server_handle.clone();
    let servers = servers.to_vec();
    let caller_cwd = caller_cwd.map(std::path::Path::to_path_buf);
    let vault = vault.cloned();
    let (tx, rx) = tokio::sync::mpsc::channel(MCP_CONNECT_CAPACITY);

    tokio::spawn(async move {
        // A batch-level failure stands in for the whole batch: every enabled
        // server is down with the reason, so the attach still runs and the rows
        // say why. No connect outcome may stop the session.
        let batch = match connect_servers(
            &handle,
            &servers,
            caller_cwd.as_deref(),
            max_tool_result_bytes,
            vault.as_ref(),
            CONNECT_DEADLINE,
        )
        .await
        {
            Ok(batch) => batch,
            Err(message) => {
                log::warn!("MCP connect failed for the whole batch: {message}");
                failed_connect_batch(&servers, &message)
            }
        };
        let _ = tx.send(batch).await;
    });

    Some(rx)
}

/// Fold a spawned connect into the runtime before the first turn: the batch
/// waits for its connect, and a batch that cannot attach is logged rather than
/// fatal.
pub async fn settle_mcp_connect<R: McpManagement>(
    runtime: &mut R,
    connect: Option<tokio::sync::mpsc::Receiver<McpRuntime>>,
) {
    let Some(mut rx) = connect else {
        return;
    };
    let Some(batch) = rx.recv().await else {
        log::warn!("the MCP connect ended without a batch");
        return;
    };
    if let Err(e) = runtime.attach_mcp_connect_batch(batch) {
        log::warn!("the MCP connect batch did not attach: {e}");
    }
}

// endregion: --- Functions
