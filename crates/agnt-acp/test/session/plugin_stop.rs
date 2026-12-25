//! The plugin `on_agent_stopped` handler a session's end delivers, driven through
//! the session manager: closing, deleting and the process-exit path each drain
//! the observer that carries the process-wide stop.
//!
//! The stop is a process-wide record, not a per-session one: the surface publishes
//! `AgentEvent::Shutdown` on the agent channel, every session's plugins hear it
//! through the observer they subscribed with, and the end path drains that
//! observer before the session drops.
//!
//! The session is built by `MockRuntimeBuilder` with a startup plugin
//! configuration holding an absolute script path, so the fixture reads no
//! config.toml and mutates no environment.

use super::*;

use agnt_runtime::bus::{AgentEvent, AgentTx};
use agnt_runtime::config::PluginsConfig;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Test Support

/// The plugin script: a manifest that declares only `on_agent_stopped`, and the
/// handler that records that it ran.
///
/// The journal path comes from the handler's own context cwd, so one script
/// serves every session of a test and each session writes its own file.
const PLUGIN_SCRIPT: &str = r#"
def plugin_manifest [] {
    {
        name: "journaler"
        version: "0.1.0"
        capabilities: ["on_agent_stopped"]
        tools: []
    }
}

def on_agent_stopped [context] {
    "stopped" | save --force ($context.cwd | path join "agent-stop.txt")
}
"#;

/// The same plugin script as a Lua script: the same manifest and the same stop
/// handler, journalling through `io` into the handler's own context cwd.
///
/// Discovery reads the entry script of the backend the build carries, so the
/// directory holds both scripts and one of them is inert. Both backends run the
/// one test body.
const PLUGIN_SCRIPT_LUA: &str = r#"
plugin_manifest({
    name = "journaler",
    version = "0.1.0",
    capabilities = { "on_agent_stopped" },
    tools = {},
})

function on_agent_stopped(context)
    local journal = context.cwd .. "/agent-stop.txt"
    local file = assert(io.open(journal, "w"), "the stop journal must open: " .. journal)
    file:write("stopped")
    file:close()
end
"#;

/// The startup plugin configuration the mock runtime carries: one plugin,
/// written as a plugin directory under `dir`.
fn plugin_config(dir: &Path) -> Result<PluginConfig> {
    let plugins = dir.join("plugins");
    let module = plugins.join("journaler");
    std::fs::create_dir_all(&module)?;
    std::fs::write(module.join("mod.nu"), PLUGIN_SCRIPT)?;
    std::fs::write(module.join("init.lua"), PLUGIN_SCRIPT_LUA)?;
    Ok(PluginConfig {
        plugins: PluginsConfig {
            path: Some(plugins.display().to_string()),
            exec_timeout: None,
        },
        ..PluginConfig::default()
    })
}

/// The manager of one test, subscribed to the agent channel the test drives.
///
/// Subscribing before the first session is the surface's own order: the channel
/// exists at process entry, sessions come and go.
async fn manager_over(root: &Path) -> Result<(AcpSessionManager<MockRuntimeBuilder>, AgentTx)> {
    let agent_tx = AgentTx::new("agent", 16);
    let manager = manager_with_builder(
        root,
        MockRuntimeBuilder::default().with_plugins(plugin_config(root)?),
    )
    .await?
    .with_agent_channel(agent_tx.clone());
    Ok((manager, agent_tx))
}

/// Publish the process-wide stop every session's plugins observe.
async fn publish_stop(agent_tx: &AgentTx) {
    let _ = agent_tx
        .send(AgentEvent::Shutdown {
            reason: "completed".to_string(),
        })
        .await;
}

/// The stop handler's journal of the session rooted at `cwd`, read once the
/// session's end has returned.
fn read_journal(cwd: &Path) -> Result<String> {
    let journal = cwd.join("agent-stop.txt");
    let stopped = std::fs::read_to_string(&journal).map_err(|e| {
        format!(
            "the plugin's on_agent_stopped handler must have run when the session ended ({}): {e}",
            journal.display()
        )
    })?;
    Ok(stopped.trim().to_string())
}

// endregion: --- Test Support

// region:    --- Tests

/// WHEN `close_session` closes an open session whose plugin declares a stop
/// handler, THEN the handler's journal SHALL be written when the call returns.
#[tokio::test]
async fn test_session_manager_close_session_delivers_agent_stop() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let (manager, agent_tx) = manager_over(temp.path()).await?;
    let cwd = session_cwd(temp.path(), "session-cwd")?;
    let session_id = manager.new_session(cwd.clone(), Vec::new()).await?;

    // -- Exec
    publish_stop(&agent_tx).await;
    manager.close_session(&session_id).await?;

    // -- Check
    assert_eq!(
        read_journal(&cwd)?,
        "stopped",
        "the stop handler's write must be on disk when close_session returns"
    );
    Ok(())
}

/// WHEN `delete_session` deletes an open session whose plugin declares a stop
/// handler, THEN the handler's journal SHALL be written when the call returns.
#[tokio::test]
async fn test_session_manager_delete_session_delivers_agent_stop() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let (manager, agent_tx) = manager_over(temp.path()).await?;
    let cwd = session_cwd(temp.path(), "session-cwd")?;
    let session_id = manager.new_session(cwd.clone(), Vec::new()).await?;

    // -- Exec
    publish_stop(&agent_tx).await;
    manager.delete_session(&session_id).await?;

    // -- Check
    assert_eq!(
        read_journal(&cwd)?,
        "stopped",
        "the stop handler's write must be on disk when delete_session returns"
    );
    Ok(())
}

/// WHEN `shutdown_all` runs the exit path against live sessions whose plugins
/// declare a stop handler, THEN each live session's journal SHALL be written
/// when the call returns.
#[tokio::test]
async fn test_session_manager_shutdown_all_delivers_agent_stop_to_every_session() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let (manager, agent_tx) = manager_over(temp.path()).await?;
    let first_cwd = session_cwd(temp.path(), "first-cwd")?;
    let second_cwd = session_cwd(temp.path(), "second-cwd")?;
    manager.new_session(first_cwd.clone(), Vec::new()).await?;
    manager.new_session(second_cwd.clone(), Vec::new()).await?;

    // -- Exec
    publish_stop(&agent_tx).await;
    manager.shutdown_all().await;

    // -- Check
    for cwd in [&first_cwd, &second_cwd] {
        assert_eq!(
            read_journal(cwd)?,
            "stopped",
            "every live session must deliver its stop handler on the exit path"
        );
    }
    assert!(
        manager.list_sessions().is_empty(),
        "the exit path must drain the live sessions"
    );
    Ok(())
}

// endregion: --- Tests
