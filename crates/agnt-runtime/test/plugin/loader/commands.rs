//! The loader's command registration: a plugin's declared commands land on the
//! session's registry, and a name the session cannot take skips the whole plugin.
//!
//! The fixture plugin declares one command beside one tool. The generated plugins
//! declare one command each, so a name collision is the only reason a load fails
//! and the skip's reason is the collision.

use std::path::{Path, PathBuf};

use agnt_kernel::PluginCommandSummary;

use crate::agent_context::AgentContext;
use crate::bus::{Bus, FactRecord, FactsRx};
use crate::config::PluginConfig;
use crate::plugin::PluginHost;
use crate::types::ToolServer;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

/// WHEN a plugin declares a command, THE `PluginHost::load` method SHALL register
/// that command on the session's registry and publish the plugin as loaded.
#[tokio::test]
async fn test_plugin_loader_registers_a_declared_command() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let plugins = fixture_plugins("commands");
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
    assert!(
        facts
            .iter()
            .any(|fact| matches!(fact, FactRecord::PluginLoaded { name, .. } if name == "team")),
        "a plugin whose commands register must be published as loaded: {facts:?}"
    );
    let command = host
        .commands()
        .get("team")
        .ok_or("the registry must hold the declared command")?;
    assert_eq!(
        command.description, "Show the team roster.",
        "the registry must carry the declared description"
    );
    assert_eq!(
        command.instruction, "List the team roster and summarize it.",
        "the registry must carry the declared instruction"
    );
    assert_eq!(
        command.tools,
        vec!["roster".to_string()],
        "the registry must carry the tools the command names"
    );
    let published: Vec<&PluginCommandSummary> = facts
        .iter()
        .filter_map(|fact| match fact {
            FactRecord::PluginLoaded { commands, .. } => Some(commands),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(
        published,
        vec![&PluginCommandSummary {
            name: "team".to_string(),
            description: "Show the team roster.".to_string(),
        }],
        "the loaded fact must summarize the registered command: {facts:?}"
    );
    Ok(())
}

/// WHEN a plugin declares commands, THE `PluginLoaded` fact SHALL carry one
/// summary per accepted command in declaration order, not in sorted order, each
/// carrying the declared name and the declared description.
#[tokio::test]
async fn test_plugin_loader_publishes_command_summaries_in_declaration_order() -> Result<()> {
    // -- Setup & Fixtures: the declaration lists `second` before `first`.
    let temp = tempfile::tempdir()?;
    let plugins = temp.path().join("plugins");
    write_plugin(&plugins.join("pair"), &two_command_script())?;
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
    let published = facts.iter().find_map(|fact| match fact {
        FactRecord::PluginLoaded { commands, .. } => Some(commands),
        _ => None,
    });
    let Some(commands) = published else {
        return Err(format!("a loaded plugin must publish PluginLoaded: {facts:?}").into());
    };
    assert_eq!(
        commands,
        &vec![
            PluginCommandSummary {
                name: "second".to_string(),
                description: "Run the second command.".to_string(),
            },
            PluginCommandSummary {
                name: "first".to_string(),
                description: "Run the first command.".to_string(),
            },
        ],
        "the fact must carry the declared summaries in declaration order"
    );
    Ok(())
}

/// IF a declared command's name equals a host slash label, THEN THE
/// `PluginHost::load` method SHALL skip that plugin with a reason naming the
/// collision, and register nothing.
#[tokio::test]
async fn test_plugin_loader_skips_a_command_that_collides_with_a_host_label() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let plugins = temp.path().join("plugins");
    write_plugin(&plugins.join("shadow"), &command_script("shadow", "help"))?;
    let mut host = PluginHost::new(
        temp.path(),
        ToolServer::new().run(),
        Bus::default(),
        PluginConfig::default(),
    );

    // -- Exec
    host.load(&plugins, AgentContext::default()).await;

    // -- Check
    let [FactRecord::PluginSkipped { name, error }] = host.summary() else {
        return Err(format!(
            "the colliding plugin must be the only record: {:?}",
            host.summary()
        )
        .into());
    };
    assert_eq!(name, "shadow", "the skip must name the plugin directory");
    assert!(
        error.contains("/help"),
        "the reason must name the host label the command collides with: {error}"
    );
    assert!(
        host.commands().is_empty(),
        "a skipped plugin must register no command: {:?}",
        host.commands()
    );
    Ok(())
}

/// WHEN two plugins register the same command name, THE `PluginHost::load` method
/// SHALL keep the first and skip the second with a reason naming the name.
#[tokio::test]
async fn test_plugin_loader_skips_a_command_a_later_plugin_repeats() -> Result<()> {
    // -- Setup & Fixtures: discovery answers the directories sorted by name.
    let temp = tempfile::tempdir()?;
    let plugins = temp.path().join("plugins");
    write_plugin(&plugins.join("a-first"), &command_script("first", "team"))?;
    write_plugin(&plugins.join("b-second"), &command_script("second", "team"))?;
    let mut host = PluginHost::new(
        temp.path(),
        ToolServer::new().run(),
        Bus::default(),
        PluginConfig::default(),
    );

    // -- Exec
    host.load(&plugins, AgentContext::default()).await;

    // -- Check
    let command = host
        .commands()
        .get("team")
        .ok_or("the first plugin's command must be registered")?;
    assert_eq!(
        command.instruction, "Run the first command.",
        "the plugin loaded first must keep the name"
    );
    assert_eq!(
        host.commands().len(),
        1,
        "the second plugin's commands must not register: {:?}",
        host.commands()
    );
    let skipped: Vec<&String> = host
        .summary()
        .iter()
        .filter_map(|fact| match fact {
            FactRecord::PluginSkipped { error, .. } => Some(error),
            _ => None,
        })
        .collect();
    let [error] = *skipped.as_slice() else {
        return Err(format!("the second plugin must be skipped: {:?}", host.summary()).into());
    };
    assert!(
        error.contains("team"),
        "the reason must name the command the session already holds: {error}"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// A plugin script declaring one tool and two commands, listed `second` then
/// `first`, so a fact that sorts the names is distinguishable from one that keeps
/// the declaration order.
fn two_command_script() -> String {
    r#"def plugin_manifest [] {
    {
        name: "pair"
        version: "0.1.0"
        capabilities: []
        tools: [
            {
                name: "pair-tool"
                description: "Run the pair tool."
                parameters: { type: "object" }
            }
        ]
        commands: [
            {
                name: "second"
                description: "Run the second command."
                instruction: "Run the second command."
                tools: ["pair-tool"]
            }
            {
                name: "first"
                description: "Run the first command."
                instruction: "Run the first command."
                tools: ["pair-tool"]
            }
        ]
    }
}

def pair-tool [] { null }
"#
    .to_string()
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

/// Write `script` as the `mod.nu` of the plugin directory `plugin`.
fn write_plugin(plugin: &Path, script: &str) -> Result<()> {
    std::fs::create_dir_all(plugin)?;
    std::fs::write(plugin.join("mod.nu"), script)?;
    Ok(())
}

/// A plugin script declaring one tool and one command: the tool as `<plugin>-tool`,
/// the command as `command`, so two plugins can agree on a command name and differ
/// on everything else.
fn command_script(plugin: &str, command: &str) -> String {
    format!(
        r#"def plugin_manifest [] {{
    {{
        name: "{plugin}"
        version: "0.1.0"
        capabilities: []
        tools: [
            {{
                name: "{plugin}-tool"
                description: "Run the {plugin} tool."
                parameters: {{ type: "object" }}
            }}
        ]
        commands: [
            {{
                name: "{command}"
                description: "Run the {plugin} command."
                instruction: "Run the {plugin} command."
                tools: ["{plugin}-tool"]
            }}
        ]
    }}
}}

def {plugin}-tool [] {{ null }}
"#
    )
}

// endregion: --- Test Support
