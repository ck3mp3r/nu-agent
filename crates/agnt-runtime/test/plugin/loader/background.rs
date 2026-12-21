//! The background plugin load: the spawn seam, the host it lands, and the facts
//! the session's bus carries from a load that runs off the startup path.

use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::sync::mpsc;

use crate::agent_context::AgentContext;
use crate::bus::{Bus, FactRecord, FactsRx};
use crate::config::PluginConfig;
use crate::plugin::{
    PluginHost, PluginLoadSignal, PluginLoadTarget, settle_plugin_load, spawn_plugin_load,
};
use crate::types::ToolServer;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The load the settle waits for is bounded by this in the tests: a settle that
/// never lands must fail them rather than hang.
const LANDING_BOUND: Duration = Duration::from_secs(5);

// region:    --- Tests

/// IF the plugin directory holds no plugin, THEN the spawned load SHALL end at
/// once and its signal SHALL fire, so a mode that waits for it waits for nothing.
#[tokio::test]
async fn spawn_plugin_load_empty_directory_lands_at_once() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let plugins = temp.path().join("plugins");
    std::fs::create_dir_all(&plugins)?;
    let host = host_over(temp.path());
    host.display().set_width(42);

    // -- Exec
    let mut load = spawn_plugin_load(host, Some(plugins), AgentContext::default());
    let landed = tokio::time::timeout(LANDING_BOUND, load.recv()).await?;

    // -- Check
    let host = landed.ok_or("the signal must fire with the host the load ran on")?;
    assert_eq!(
        host.display().width(),
        42,
        "the host the load ran on must be the host the signal carries"
    );
    assert!(
        host.summary().is_empty(),
        "a directory that holds no plugin must load none: {:?}",
        host.summary()
    );
    Ok(())
}

/// IF the session has no plugin directory to scan, THEN the spawned load SHALL
/// end at once and its signal SHALL fire with the host unchanged.
#[tokio::test]
async fn spawn_plugin_load_no_directory_lands_at_once() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let host = host_over(temp.path());
    host.display().set_width(24);

    // -- Exec
    let mut load = spawn_plugin_load(host, None, AgentContext::default());
    let landed = tokio::time::timeout(LANDING_BOUND, load.recv()).await?;

    // -- Check
    let host = landed.ok_or("the signal must fire with the host the load ran on")?;
    assert_eq!(
        host.display().width(),
        24,
        "the host must arrive unchanged when there is no directory to scan"
    );
    assert!(
        host.summary().is_empty(),
        "a session with no plugin directory must load no plugin"
    );
    Ok(())
}

/// WHEN a mode waits for the load, THEN the settle SHALL install the host only
/// after it lands: the mode's first turn never runs ahead of the load.
#[tokio::test]
async fn settle_plugin_load_waits_for_the_host_then_installs_it() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let (tx, rx) = mpsc::channel::<PluginHost>(1);
    let mut target = RecordingTarget::default();
    let settling = tokio::spawn(async move {
        settle_plugin_load(&mut target, rx).await;
        target
    });

    // -- Exec: the host has not landed, so the settle has not installed it.
    tokio::time::sleep(Duration::from_millis(50)).await;
    let waiting = !settling.is_finished();
    let host = host_over(temp.path());
    host.display().set_width(77);
    tx.send(host)
        .await
        .map_err(|e| format!("the host must reach the settle: {e}"))?;
    let target = settling.await?;

    // -- Check
    assert!(waiting, "the settle must wait for the load");
    assert_eq!(
        target.installed,
        vec![77],
        "the host the load ran on must be the one the settle installs"
    );
    assert_eq!(
        target.deferred, 0,
        "a waited load is installed, never deferred"
    );
    Ok(())
}

/// WHEN the background load loads a plugin, THEN the session's bus SHALL carry
/// the same `PluginLoaded` fact the awaited load publishes, and the host the
/// signal carries SHALL retain the same record.
#[tokio::test]
async fn spawn_plugin_load_publishes_the_loaded_fact_on_the_session_bus() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let bus = Bus::default();
    let mut facts_rx = bus.facts().subscribe();
    let host = PluginHost::new(
        temp.path(),
        ToolServer::new().run(),
        bus.clone(),
        PluginConfig::default(),
    );

    // -- Exec
    let mut load = spawn_plugin_load(
        host,
        Some(fixture_plugins("tools")),
        AgentContext::default(),
    );
    let landed = tokio::time::timeout(LANDING_BOUND, load.recv()).await?;
    let facts = drain_facts(&mut facts_rx);

    // -- Check
    let host = landed.ok_or("the load must send its host")?;
    let [
        FactRecord::PluginLoaded {
            name,
            version,
            capabilities,
            tools,
            commands,
        },
    ] = facts.as_slice()
    else {
        return Err(format!("the background load must publish one PluginLoaded: {facts:?}").into());
    };
    assert_eq!(
        name, "greeter",
        "the fact must carry the name the manifest declares"
    );
    assert_eq!(
        version, "0.1.0",
        "the fact must carry the version the manifest declares"
    );
    assert!(
        capabilities.is_empty(),
        "a plugin that declares only tools must carry no capability"
    );
    assert_eq!(
        tools.as_slice(),
        &["greet".to_string(), "add".to_string()],
        "the fact must carry the declared tool names, in declaration order"
    );
    assert!(
        commands.is_empty(),
        "a plugin that declares no command must carry no command name"
    );
    assert_eq!(
        host.summary(),
        facts.as_slice(),
        "the host the signal carries must retain the record the bus carries"
    );
    Ok(())
}

/// IF a plugin cannot be loaded, THEN the background load SHALL publish the same
/// `PluginSkipped` fact the awaited load publishes, and the session SHALL run on.
#[tokio::test]
async fn spawn_plugin_load_publishes_the_skipped_fact_on_the_session_bus() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let plugins = temp.path().join("plugins");
    let undeclared = plugins.join("undeclared");
    std::fs::create_dir_all(&undeclared)?;
    std::fs::write(undeclared.join("mod.nu"), "def greet [] { 'hello' }\n")?;
    let bus = Bus::default();
    let mut facts_rx = bus.facts().subscribe();
    let host = PluginHost::new(
        temp.path(),
        ToolServer::new().run(),
        bus.clone(),
        PluginConfig::default(),
    );

    // -- Exec
    let mut load = spawn_plugin_load(host, Some(plugins), AgentContext::default());
    let landed = tokio::time::timeout(LANDING_BOUND, load.recv()).await?;
    let facts = drain_facts(&mut facts_rx);

    // -- Check: the load still lands its host, with the skip on the bus.
    let host = landed.ok_or("a skipped plugin must not stop the signal")?;
    let [FactRecord::PluginSkipped { name, error }] = facts.as_slice() else {
        return Err(
            format!("the background load must publish one PluginSkipped: {facts:?}").into(),
        );
    };
    assert_eq!(
        name, "undeclared",
        "the fact must name the plugin directory that failed"
    );
    assert!(
        error.contains("plugin_manifest"),
        "the fact must carry the failure that stopped the plugin: {error}"
    );
    assert_eq!(
        host.summary(),
        facts.as_slice(),
        "the host the signal carries must retain the record the bus carries"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// A runtime that records the host its settle seam installs.
#[derive(Default)]
struct RecordingTarget {
    installed: Vec<u16>,
    deferred: usize,
}

impl PluginLoadTarget for RecordingTarget {
    /// The width the installed host's display context carries: the handle is
    /// shared with the host the test built, so this names that host.
    fn install_plugin_host(&mut self, host: PluginHost) {
        self.installed.push(host.display().width());
    }

    fn defer_plugin_load(&mut self, _load: PluginLoadSignal) {
        self.deferred += 1;
    }
}

/// A host over `cwd` with nothing loaded yet.
fn host_over(cwd: &Path) -> PluginHost {
    PluginHost::new(
        cwd,
        ToolServer::new().run(),
        Bus::default(),
        PluginConfig::default(),
    )
}

/// The plugin directory fixture `scenario` points the host at.
fn fixture_plugins(scenario: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("test/plugin/fixtures/plugins")
        .join(scenario)
}

/// Every fact the subscription received, in publication order.
fn drain_facts(facts_rx: &mut FactsRx) -> Vec<FactRecord> {
    let mut facts = Vec::new();
    while let Ok(fact) = facts_rx.try_recv() {
        facts.push(fact);
    }
    facts
}

// endregion: --- Test Support
