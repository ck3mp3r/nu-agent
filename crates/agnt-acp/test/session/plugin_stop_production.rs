//! The plugin `on_agent_stopped` handler at the session's end, driven through the
//! session manager: closing, deleting and the process-exit path each await the
//! handler's write before the session drops.
//!
//! The sessions are built by the production [`DefaultRuntimeBuilder`], so the
//! `[plugins]` table is read from a real config.toml and the real plugin host
//! discovers the plugin directory. Reading config from disk and building a
//! provider client makes these tests integration tests.

use super::*;

use crate::session::DefaultRuntimeBuilder;
use agnt_runtime::bus::{AgentEvent, AgentTx};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Test Support

/// Base config.toml: one `default` role on the `ollama` provider, plus one plugin
/// directory that only declares a stop handler.
///
/// `ollama` builds its client from `base_url` alone — no credential, no network
/// call — so session construction stays offline.
const PLUGIN_CONFIG: &str = r#"
[models.default]
model = "ollama/llama3"

[providers.ollama]
base_url = "http://localhost:11434"

[plugins]
path = "plugins"
"#;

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

/// Write the plugin directory and the config that points at it under `dir`.
fn write_plugin_config(dir: &Path) -> Result<()> {
    let module = dir.join("plugins/journaler");
    std::fs::create_dir_all(&module)?;
    std::fs::write(module.join("mod.nu"), PLUGIN_SCRIPT)?;
    std::fs::write(module.join("init.lua"), PLUGIN_SCRIPT_LUA)?;
    std::fs::write(dir.join("config.toml"), PLUGIN_CONFIG)?;
    Ok(())
}

/// A manager over `dir` whose sessions are built by the production builder, plus
/// the process-wide agent channel the test publishes the stop on.
///
/// Subscribing before the first session is the surface's own order: the channel
/// exists at process entry, sessions come and go.
fn production_manager(dir: &Path) -> (AcpSessionManager<DefaultRuntimeBuilder>, AgentTx) {
    let agent_tx = AgentTx::new("agent", 16);
    let manager = AcpSessionManager::new(
        rig_config(dir),
        test_paths(dir),
        tokio::runtime::Handle::current(),
    )
    .with_agent_channel(agent_tx.clone());
    (manager, agent_tx)
}

/// Publish the process-wide stop every session's plugins observe.
async fn publish_stop(agent_tx: &AgentTx) {
    let _ = agent_tx
        .send(AgentEvent::Shutdown {
            reason: "completed".to_string(),
        })
        .await;
}

/// Force the env-only vault backend so config load never probes the OS keychain.
///
/// nextest runs each test in its own process, so mutating the process
/// environment here cannot race with another test.
fn force_env_only_vault() {
    // SAFETY: nextest gives each test its own process, so no other thread
    // reads the environment concurrently.
    unsafe { std::env::set_var("AGENT_VAULT_BACKEND", "env") }
}

/// Point the XDG config lookup at `dir`, so no host persona file can change the
/// model a session starts on.
fn isolate_xdg_config(dir: &Path) {
    // SAFETY: nextest gives each test its own process, so no other thread
    // reads the environment concurrently.
    unsafe { std::env::set_var("XDG_CONFIG_HOME", dir) }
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
    force_env_only_vault();
    let temp = tempfile::tempdir()?;
    isolate_xdg_config(temp.path());
    write_plugin_config(temp.path())?;
    let (manager, agent_tx) = production_manager(temp.path());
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
    force_env_only_vault();
    let temp = tempfile::tempdir()?;
    isolate_xdg_config(temp.path());
    write_plugin_config(temp.path())?;
    let (manager, agent_tx) = production_manager(temp.path());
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
    force_env_only_vault();
    let temp = tempfile::tempdir()?;
    isolate_xdg_config(temp.path());
    write_plugin_config(temp.path())?;
    let (manager, agent_tx) = production_manager(temp.path());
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
