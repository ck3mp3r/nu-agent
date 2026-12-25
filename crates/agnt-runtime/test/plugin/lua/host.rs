//! The Lua host bridges: the log sink, the readable settings, the display
//! context and the managed shell-out answer what a Nushell plugin's bridges
//! answer for the same services.

use std::path::Path;

use serde_json::json;

use crate::agent_context::AgentContext;
use crate::bus::Bus;
use crate::config::{PluginConfig, StoreType, StoreTypeConfig};
use crate::plugin::engine::{EngineError, EvalClass};
use crate::plugin::lua::LuaEngine;
use crate::plugin::on_prompt::PromptBudget;
use crate::plugin::{DisplayContext, HostServices, PluginHost};
use crate::types::ToolServer;

use super::support::{self, CaptureSink, Result, declared, engine, write_script};

// region:    --- Fixtures

/// A plugin whose tool logs one line at every level the `log` bridge offers.
const LOG_SCRIPT: &str = r#"
function speak()
    log.info("warming up")
    log.warn("low on tea")
    log.error("out of tea")
    return "logged"
end
"#;

/// A plugin whose tools read the settings and the display context.
const READER_SCRIPT: &str = r#"
function settings()
    local all = config.get()
    local count = 0
    for _ in pairs(all) do
        count = count + 1
    end
    return {
        keys = count,
        agents = all.agents,
        personas = all.personas,
        plugins = all.plugins,
        theme = all.theme,
        a2a = all["a2a-enabled"],
        store = all["session-store"],
        languages = all["highlight-languages"],
        width = all["terminal-width"],
        palette = all.palette,
    }
end

function theme()
    return config.get("theme")
end

function display()
    return { width = ui.width(), palette = ui.palette() }
end
"#;

/// A plugin whose tool reads a setting no script may read.
const REFUSING_SCRIPT: &str = r#"
function providers()
    return config.get("providers")
end
"#;

/// A plugin whose tool runs one command through the managed shell-out.
const EXEC_SCRIPT: &str = r#"
function shout(word)
    return exec("printf", { word })
end

function fail()
    return exec("sh", { "-c", "echo oops >&2; exit 3" })
end
"#;

/// The palette a surface publishes for the tests.
fn palette() -> serde_json::Value {
    json!({ "accent": "blue", "rules": ["one", "two"] })
}

/// The configuration the settings tests read: every readable key is set, so no
/// key is absent from the whole read.
fn config() -> PluginConfig {
    PluginConfig {
        theme: Some("dracula".to_string()),
        a2a_enabled: Some(true),
        highlight_languages: Some(vec!["rust".to_string()]),
        session_store: Some(StoreTypeConfig {
            store_type: StoreType::Memory,
        }),
        ..PluginConfig::default()
    }
}

/// The persona directory the settings tests scan, holding two personas and the
/// agent chain file.
fn agents_dir(temp: &tempfile::TempDir) -> Result<std::path::PathBuf> {
    let dir = temp.path().join("agents");
    std::fs::create_dir_all(&dir)?;
    for name in ["researcher.md", "developer.md", "AGENTS.md"] {
        std::fs::write(dir.join(name), "---\nname: persona\n---\n")?;
    }
    Ok(dir)
}

/// An engine over `temp` whose bridges read `config()` and `palette()`.
fn reader_engine(temp: &tempfile::TempDir, script: &Path) -> Result<LuaEngine> {
    let services = HostServices::new(
        config(),
        DisplayContext::new(100, palette()),
        agents_dir(temp)?,
    );
    declared(LuaEngine::new(temp.path(), services)?, script)
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN a Lua plugin logs a line at each level, THEN THE host's sink SHALL receive
/// each line with the level it was written at.
#[tokio::test]
async fn test_plugin_lua_host_log_bridge_forwards_to_the_sink() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let sink = CaptureSink::new();
    let script = write_script(&temp, "logger", &support::script("logger", LOG_SCRIPT))?;
    let engine =
        LuaEngine::with_log_sink(temp.path(), HostServices::default(), sink.clone(), None)?;
    let engine = declared(engine, &script)?;

    // -- Exec
    let answer = engine
        .eval_command("speak", json!({}), EvalClass::Tool)
        .await?;

    // -- Check
    assert_eq!(answer, json!("logged"));
    assert_eq!(
        sink.records(),
        vec![
            (log::Level::Info, "warming up".to_string()),
            (log::Level::Warn, "low on tea".to_string()),
            (log::Level::Error, "out of tea".to_string()),
        ],
        "each `log` call must hand the named level and the line to the sink"
    );
    Ok(())
}

/// WHEN a Lua plugin reads the settings, THEN THE `config` bridge SHALL answer
/// the nine readable keys the Nushell `agent-config` Decl answers.
#[tokio::test]
async fn test_plugin_lua_host_config_bridge_reads_the_readable_settings() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = write_script(&temp, "reader", &support::script("reader", READER_SCRIPT))?;
    let engine = reader_engine(&temp, &script)?;

    // -- Exec
    let answer = engine
        .eval_command("settings", json!({}), EvalClass::Tool)
        .await?;
    let theme = engine
        .eval_command("theme", json!({}), EvalClass::Tool)
        .await?;

    // -- Check
    assert_eq!(
        answer.get("keys").and_then(|value| value.as_u64()),
        Some(9),
        "the whole read must carry the nine readable keys, got {answer}"
    );
    assert_eq!(answer.get("theme"), Some(&json!("dracula")));
    assert_eq!(answer.get("a2a"), Some(&json!(true)));
    assert_eq!(answer.get("store"), Some(&json!("memory")));
    assert_eq!(answer.get("width"), Some(&json!(100)));
    assert_eq!(answer.get("languages"), Some(&json!(["rust"])));
    assert_eq!(
        answer.get("personas"),
        Some(&json!(["developer", "researcher"])),
        "the personas key must answer every persona file's stem, sorted, and never the chain file"
    );
    assert_eq!(answer.get("palette"), Some(&palette()));
    assert_eq!(
        answer.pointer("/agents/default"),
        Some(&json!("planner")),
        "the agents setting must carry the resolved default persona"
    );
    assert_eq!(
        theme,
        json!({ "theme": "dracula" }),
        "a field read must answer that setting alone under its own name"
    );
    Ok(())
}

/// IF a Lua plugin asks for a setting the bridge does not expose, THEN THE read
/// SHALL be refused and name the readable settings.
#[tokio::test]
async fn test_plugin_lua_host_config_bridge_refuses_an_unreadable_setting() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = write_script(
        &temp,
        "refusing",
        &support::script("refusing", REFUSING_SCRIPT),
    )?;
    let engine = reader_engine(&temp, &script)?;

    // -- Exec
    let failure = engine
        .eval_command("providers", json!({}), EvalClass::Tool)
        .await
        .err()
        .ok_or("the provider blocks are not readable from a script")?;

    // -- Check
    let EngineError::Lua(message) = &failure else {
        return Err(format!("an unreadable setting must raise a Lua failure: {failure:?}").into());
    };
    assert!(
        message.contains("not a readable setting"),
        "the refusal must state that the setting is unreadable, got {message}"
    );
    assert!(
        message.contains("terminal-width") && message.contains("palette"),
        "the refusal must list the readable settings, got {message}"
    );
    Ok(())
}

/// WHEN a Lua plugin reads the display context, THEN THE `ui` bridge SHALL answer
/// the width and the palette the surface last published.
#[tokio::test]
async fn test_plugin_lua_host_ui_bridge_reads_the_display_context() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = write_script(&temp, "reader", &support::script("reader", READER_SCRIPT))?;
    let display = DisplayContext::new(100, palette());
    let services = HostServices::new(config(), display.clone(), agents_dir(&temp)?);
    let engine = declared(LuaEngine::new(temp.path(), services)?, &script)?;

    // -- Exec
    let first = engine
        .eval_command("display", json!({}), EvalClass::Tool)
        .await?;
    display.set_width(120);
    display.set_palette(json!({ "accent": "red" }));
    let second = engine
        .eval_command("display", json!({}), EvalClass::Tool)
        .await?;

    // -- Check
    assert_eq!(
        first,
        json!({ "width": 100, "palette": palette() }),
        "the bridge must answer the width and palette the surface published"
    );
    assert_eq!(
        second,
        json!({ "width": 120, "palette": { "accent": "red" } }),
        "a surface that publishes a new width must be read on the next call"
    );
    Ok(())
}

/// WHEN a Lua plugin runs a command through the `exec` bridge, THEN THE call
/// SHALL answer the output record the Nushell Decl answers.
#[tokio::test]
async fn test_plugin_lua_host_exec_bridge_answers_the_output_record() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = write_script(&temp, "sheller", &support::script("sheller", EXEC_SCRIPT))?;
    let engine = declared(engine(temp.path())?, &script)?;

    // -- Exec
    let shouted = engine
        .eval_command("shout", json!({ "word": "tea" }), EvalClass::Tool)
        .await?;
    let failed = engine
        .eval_command("fail", json!({}), EvalClass::Tool)
        .await?;

    // -- Check
    assert_eq!(
        shouted,
        json!({ "stdout": "tea", "stderr": "", "exit_code": 0 }),
        "the record must carry what the command wrote and how it exited"
    );
    assert_eq!(
        failed,
        json!({ "stdout": "", "stderr": "oops\n", "exit_code": 3 }),
        "a failing command must still answer its record"
    );
    Ok(())
}

/// WHEN the host loads a Lua plugin, THEN THE engine it builds SHALL carry the
/// session's resolved config into the plugin's `config` bridge.
#[tokio::test]
async fn test_plugin_lua_host_loaded_engine_reads_the_resolved_config() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let config = PluginConfig {
        theme: Some("dracula".to_string()),
        ..PluginConfig::default()
    };
    let mut host = PluginHost::new(temp.path(), ToolServer::new().run(), Bus::default(), config);
    let fixtures =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("test/plugin/fixtures/plugins/host-bridge");

    // -- Exec
    host.load(&fixtures, AgentContext::default()).await;
    let composed = host
        .prompt()
        .compose("remember the milk", PromptBudget::resolve(None))
        .await;

    // -- Check
    assert_eq!(
        composed.map(|augmentation| augmentation.text().to_string()),
        Some("dracula".to_string()),
        "the loaded engine must answer the theme the session resolved"
    );
    Ok(())
}

// endregion: --- Tests
