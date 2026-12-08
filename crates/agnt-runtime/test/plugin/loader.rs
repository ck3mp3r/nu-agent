//! The loader's outcome per plugin: one fact snapshot for every plugin it loaded,
//! one for every plugin it skipped, and one confirmation line in the log for
//! every plugin it loaded.
//!
//! Every test drives `PluginHost::load` over a real plugin directory, so what is
//! asserted is what a real load produces. The fact tests read the session's facts
//! concern — the same records a surface receives — and the confirmation test reads
//! the records the load itself wrote. The loaded plugin declares two tools; the
//! skipped plugin declares no manifest the host can read.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use log::Level;

use crate::agent_context::AgentContext;
use crate::bus::{Bus, FactRecord, FactsRx};
use crate::config::PluginConfig;
use crate::plugin::PluginHost;
use crate::plugin::engine::ToolGate;
use crate::types::ToolServer;

use super::ToolsInterruptGuard;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

/// The turn's interrupt is turn-scoped: a scope exit with nothing in flight stands
/// it down at once, so no interrupt outlives the turn that raised it.
#[test]
fn test_plugin_loader_tools_interrupt_stands_down_at_the_turn_scope_exit() -> Result<()> {
    // -- Setup & Fixtures
    let gate = ToolGate::new();
    let flag = gate.interrupt();
    flag.store(true, Ordering::Relaxed);

    // -- Exec
    {
        let _guard = ToolsInterruptGuard::new(gate.clone());
    }

    // -- Check
    assert!(
        !flag.load(Ordering::Relaxed),
        "a scope exit with no call in flight must clear the flag"
    );
    Ok(())
}

/// A cancelled turn answers while the plugin tool call it started is still
/// running, and that call's `exec` child is killed by the flag. The scope exit
/// must therefore leave the flag armed until the last call finishes — the
/// interrupt outlives its turn, never its consumers.
#[test]
fn test_plugin_loader_tools_interrupt_outlives_the_scope_that_raised_it() -> Result<()> {
    // -- Setup & Fixtures
    let gate = ToolGate::new();
    let flag = gate.interrupt();
    gate.enter();
    flag.store(true, Ordering::Relaxed);

    // -- Exec
    {
        let _guard = ToolsInterruptGuard::new(gate.clone());
    }
    let armed_after_the_scope_exit = flag.load(Ordering::Relaxed);
    gate.leave();

    // -- Check
    assert!(
        armed_after_the_scope_exit,
        "the flag must stay armed while the turn's own call is in flight"
    );
    assert!(
        !flag.load(Ordering::Relaxed),
        "the last call to finish must clear it"
    );
    Ok(())
}

/// WHEN a plugin loads, THE `PluginHost::load` method SHALL publish
/// `FactRecord::PluginLoaded` with the manifest's name, version, capabilities and
/// tool names.
#[tokio::test]
async fn test_plugin_loader_publishes_a_loaded_plugin() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let plugins = fixture_plugins("tools");
    let bus = Bus::default();
    let mut facts_rx = bus.facts().subscribe();
    let mut host = PluginHost::new(
        temp.path(),
        ToolServer::new().run(),
        bus.clone(),
        PluginConfig::default(),
    );

    // -- Exec
    host.load(&plugins, AgentContext::default()).await;
    let facts = drain_facts(&mut facts_rx);

    // -- Check
    let loaded = facts.iter().find_map(|fact| match fact {
        FactRecord::PluginLoaded {
            name,
            version,
            capabilities,
            tools,
            commands,
        } => Some((name, version, capabilities, tools, commands)),
        _ => None,
    });
    let Some((name, version, capabilities, tools, commands)) = loaded else {
        return Err(format!("a loaded plugin must publish PluginLoaded: {facts:?}").into());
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
        tools,
        &vec!["greet".to_string(), "add".to_string()],
        "the fact must carry the declared tool names, in declaration order"
    );
    assert!(
        commands.is_empty(),
        "a plugin that declares no command must carry no command name"
    );
    Ok(())
}

/// IF a plugin's script does not declare itself, THEN THE `PluginHost::load`
/// method SHALL publish `FactRecord::PluginSkipped` with the plugin's name and the
/// failure that stopped it.
#[tokio::test]
async fn test_plugin_loader_publishes_a_skipped_plugin() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let plugins = temp.path().join("plugins");
    let undeclared = plugins.join("undeclared");
    std::fs::create_dir_all(&undeclared)?;
    std::fs::write(undeclared.join("mod.nu"), "def greet [] { 'hello' }\n")?;
    let bus = Bus::default();
    let mut facts_rx = bus.facts().subscribe();
    let mut host = PluginHost::new(
        temp.path(),
        ToolServer::new().run(),
        bus.clone(),
        PluginConfig::default(),
    );

    // -- Exec
    host.load(&plugins, AgentContext::default()).await;
    let facts = drain_facts(&mut facts_rx);

    // -- Check
    let skipped = facts.iter().find_map(|fact| match fact {
        FactRecord::PluginSkipped { name, error } => Some((name, error)),
        _ => None,
    });
    let Some((name, error)) = skipped else {
        return Err(format!("a skipped plugin must publish PluginSkipped: {facts:?}").into());
    };
    assert_eq!(
        name, "undeclared",
        "the fact must name the plugin directory that failed"
    );
    assert!(
        error.contains("plugin_manifest"),
        "the fact must carry the failure that stopped the plugin: {error}"
    );
    Ok(())
}

/// WHEN a plugin's manifest is read and its tools register, THE
/// `PluginHost::load_plugin` function SHALL log one info-level confirmation
/// carrying that plugin's own name, version, tool count and capability count.
#[tokio::test]
async fn test_plugin_loader_logs_the_load_confirmation() -> Result<()> {
    // -- Setup & Fixtures
    testing_logger::setup();
    let temp = tempfile::tempdir()?;
    let plugins = fixture_plugins("tools");
    let greeter = plugins.join("greeter");
    let mut host = PluginHost::new(
        temp.path(),
        ToolServer::new().run(),
        Bus::default(),
        PluginConfig::default(),
    );

    // -- Exec
    host.load(&plugins, AgentContext::default()).await;
    let logged = captured();

    // -- Check
    let confirmations: Vec<&String> = logged
        .iter()
        .filter(|(level, body)| *level == Level::Info && body.contains("greeter"))
        .map(|(_, body)| body)
        .collect();
    let [confirmation] = *confirmations.as_slice() else {
        return Err(format!(
            "a loaded plugin must log one info confirmation naming it: {logged:?}"
        )
        .into());
    };
    let expected = format!(
        "the plugin at `{}` loaded `greeter` 0.1.0: 2 tools, 0 capabilities",
        greeter.display()
    );
    assert_eq!(
        *confirmation, expected,
        "the confirmation must carry the manifest's own name, version, tool count and capability count"
    );
    Ok(())
}

/// WHEN a plugin loads while the facts ring has no subscriber, THE `PluginHost`
/// summary SHALL retain the `PluginLoaded` record the publish carries.
#[tokio::test]
async fn test_plugin_loader_retains_a_loaded_plugin_summary() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let plugins = fixture_plugins("tools");
    let mut host = PluginHost::new(
        temp.path(),
        ToolServer::new().run(),
        Bus::default(),
        PluginConfig::default(),
    );

    // -- Exec
    host.load(&plugins, AgentContext::default()).await;

    // -- Check
    let summary = host.summary();
    let [
        FactRecord::PluginLoaded {
            name,
            version,
            capabilities,
            tools,
            commands,
        },
    ] = summary
    else {
        return Err(format!("the summary must retain one loaded record: {summary:?}").into());
    };
    assert_eq!(
        name, "greeter",
        "the summary must carry the name the manifest declares"
    );
    assert_eq!(
        version, "0.1.0",
        "the summary must carry the version the manifest declares"
    );
    assert!(
        capabilities.is_empty(),
        "a plugin that declares only tools must carry no capability"
    );
    assert_eq!(
        tools.as_slice(),
        &["greet".to_string(), "add".to_string()],
        "the summary must carry the declared tool names, in declaration order"
    );
    assert!(
        commands.is_empty(),
        "the summary must carry no command name the plugin does not declare"
    );
    Ok(())
}

/// IF a plugin's script does not declare itself, THEN THE `PluginHost` summary
/// SHALL retain the `PluginSkipped` record the publish carries.
#[tokio::test]
async fn test_plugin_loader_retains_a_skipped_plugin_summary() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let plugins = temp.path().join("plugins");
    let undeclared = plugins.join("undeclared");
    std::fs::create_dir_all(&undeclared)?;
    std::fs::write(undeclared.join("mod.nu"), "def greet [] { 'hello' }\n")?;
    let mut host = PluginHost::new(
        temp.path(),
        ToolServer::new().run(),
        Bus::default(),
        PluginConfig::default(),
    );

    // -- Exec
    host.load(&plugins, AgentContext::default()).await;

    // -- Check
    let summary = host.summary();
    let [FactRecord::PluginSkipped { name, error }] = summary else {
        return Err(format!("the summary must retain one skipped record: {summary:?}").into());
    };
    assert_eq!(
        name, "undeclared",
        "the summary must name the plugin directory that failed"
    );
    assert!(
        error.contains("plugin_manifest"),
        "the summary must carry the failure that stopped the plugin: {error}"
    );
    Ok(())
}

/// WHEN a load both skips one plugin and loads another, THE `PluginHost` summary
/// SHALL retain one record per plugin, in load order.
#[tokio::test]
async fn test_plugin_loader_summary_follows_the_load_order() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let plugins = temp.path().join("plugins");
    let greeter = std::fs::read_to_string(fixture_plugins("tools").join("greeter/mod.nu"))?;
    let skipped = plugins.join("a-undeclared");
    let loaded = plugins.join("b-greeter");
    std::fs::create_dir_all(&skipped)?;
    std::fs::write(skipped.join("mod.nu"), "def greet [] { 'hello' }\n")?;
    std::fs::create_dir_all(&loaded)?;
    std::fs::write(loaded.join("mod.nu"), greeter)?;
    let mut host = PluginHost::new(
        temp.path(),
        ToolServer::new().run(),
        Bus::default(),
        PluginConfig::default(),
    );

    // -- Exec
    host.load(&plugins, AgentContext::default()).await;

    // -- Check
    let dispositions: Vec<&str> = host
        .summary()
        .iter()
        .map(|fact| match fact {
            FactRecord::PluginLoaded { .. } => "loaded",
            FactRecord::PluginSkipped { .. } => "skipped",
            _ => "other",
        })
        .collect();
    assert_eq!(
        dispositions,
        vec!["skipped", "loaded"],
        "the summary must hold one record per plugin, in load order: {:?}",
        host.summary()
    );
    Ok(())
}

/// WHEN the plugin directory holds no plugin, THE `PluginHost` summary SHALL be
/// empty.
#[tokio::test]
async fn test_plugin_loader_summary_is_empty_without_plugins() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let plugins = temp.path().join("plugins");
    std::fs::create_dir_all(&plugins)?;
    let mut host = PluginHost::new(
        temp.path(),
        ToolServer::new().run(),
        Bus::default(),
        PluginConfig::default(),
    );

    // -- Exec
    host.load(&plugins, AgentContext::default()).await;

    // -- Check
    assert!(
        host.summary().is_empty(),
        "a load that finds no plugin must retain no record: {:?}",
        host.summary()
    );
    Ok(())
}

/// WHEN the runtime hands the host a persona directory, THE engines the host
/// builds SHALL answer `agent-config personas` from it: the script reads the
/// directory the runtime resolved, never one it resolves itself.
#[tokio::test]
async fn test_plugin_loader_host_hands_the_persona_dir_to_its_engines() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let agents_dir = temp.path().join("agents");
    std::fs::create_dir_all(&agents_dir)?;
    std::fs::write(
        agents_dir.join("developer.md"),
        "---\nname: developer\n---\n",
    )?;
    let host = PluginHost::new(
        temp.path(),
        ToolServer::new().run(),
        Bus::default(),
        PluginConfig::default(),
    )
    .with_agents_dir(&agents_dir);

    // -- Exec
    let answer = host
        .plugin_engine()?
        .eval_script("agent-config personas | get personas | str join ','")
        .await?;

    // -- Check
    assert_eq!(
        answer.as_str()?,
        "developer",
        "the host's engine must answer the personas the runtime resolved"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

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

/// Every record captured on this thread since the test set up, cleared as it is
/// read.
///
/// `testing_logger` captures into a thread-local buffer, so two tests never see
/// each other's records: the records read here are the ones this test's own
/// awaited load wrote.
fn captured() -> Vec<(Level, String)> {
    let found = std::cell::RefCell::new(Vec::new());
    testing_logger::validate(|logs| {
        *found.borrow_mut() = logs
            .iter()
            .map(|log| (log.level, log.body.clone()))
            .collect();
    });
    found.into_inner()
}

// endregion: --- Test Support
