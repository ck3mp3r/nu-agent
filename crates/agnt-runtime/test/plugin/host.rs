//! The host bridges: one Decl per thing a plugin cannot own — the log sink, the
//! resolved config, the managed shell-out.
//!
//! The shell-out's own process behaviour needs real processes, so it lives in
//! `host/exec.rs` behind the integration feature. What is here needs no child:
//! registration, the log forward, the read-only config surface, and the tool
//! seam the loader registers a declared tool through.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;

use crate::agent_context::AgentContext;
use crate::bus::Bus;
use crate::config::defaults;
use crate::config::{PluginConfig, PluginsConfig};
use crate::plugin::engine::{EngineError, EvalClass};
use crate::plugin::host::LogSink;
use crate::plugin::on_prompt::PromptBudget;
use crate::plugin::{DisplayContext, EmbeddedEngine, HostServices, PluginHost};
use crate::tools::authz::{
    AskApprovalHook, AskChoice, AskContext, PermissionDecision, PermissionsConfig,
    SessionGrantCache,
};
use crate::tools::handler::{
    AuthorizationFlowContext, ToolSource, enforce_authorization_for_tool_call,
};
use crate::types::{CallId, ToolCall, ToolFunction, ToolName, ToolServer};
use nu_protocol::{ShellError, Signals};
use rig::tool::{DynamicTool, ToolExecutionError, ToolOutput};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

/// WHEN a plugin script logs a line, THE host's `log` Decl SHALL hand the level the
/// script named, and the line itself, to the host's log sink.
#[tokio::test]
async fn test_plugin_host_log_decl_forwards_to_the_log_crate() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let sink = CaptureSink::new();
    let engine = EmbeddedEngine::with_log_sink(
        temp.path(),
        Signals::empty(),
        HostServices::default(),
        sink.clone(),
        None,
    )?;

    // -- Exec
    engine
        .eval_script("log warn 'the greeter plugin is warming up'")
        .await?;

    // -- Check
    assert_eq!(
        sink.records(),
        vec![(
            log::Level::Warn,
            "the greeter plugin is warming up".to_string()
        )],
        "one `log` call must hand the named level and the line to the sink"
    );
    Ok(())
}

/// A plugin's engine is the one the loader builds, and that engine carries the
/// session's resolved config: a script that asks `agent-config` for a value gets
/// what the config set, not an empty default.
#[tokio::test]
async fn test_plugin_host_loaded_engine_reads_the_resolved_config() -> Result<()> {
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

/// The config Decl answers resolved values, one setting at a time or all at
/// once, and only the settings it names.
#[tokio::test]
async fn test_plugin_host_agent_config_reads_a_resolved_setting() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let config = PluginConfig {
        theme: Some("dracula".to_string()),
        a2a_enabled: Some(true),
        ..PluginConfig::default()
    };
    let engine = EmbeddedEngine::new(
        temp.path(),
        Signals::empty(),
        HostServices::new(
            config,
            DisplayContext::default(),
            temp.path().join("agents"),
        ),
    )?;

    // -- Exec
    let all = engine.eval_script("agent-config").await?;
    let theme = engine.eval_script("agent-config theme").await?;

    // -- Check
    let all = all.as_record()?;
    assert_eq!(
        all.get("theme").and_then(|value| value.as_str().ok()),
        Some("dracula"),
        "the whole read must carry the resolved theme"
    );
    assert_eq!(
        all.get("a2a-enabled")
            .and_then(|value| value.as_bool().ok()),
        Some(true),
        "the whole read must carry the resolved a2a switch"
    );
    assert_eq!(
        theme
            .as_record()?
            .get("theme")
            .and_then(|value| value.as_str().ok()),
        Some("dracula"),
        "a field read must answer that setting alone"
    );
    Ok(())
}

/// The config Decl is read-only: there is no setter, and the provider blocks —
/// where the API keys live — are not on the readable list either.
#[tokio::test]
async fn test_plugin_host_agent_config_exposes_no_write() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;

    // -- Exec
    let readable = engine.eval_script("agent-config").await?;
    let refused = engine.eval_script("agent-config providers").await;

    // -- Check
    assert!(
        readable.as_record()?.get("providers").is_none(),
        "the provider blocks must never be readable from a script"
    );
    match refused {
        Err(EngineError::Eval(error)) => match *error {
            ShellError::Generic(reason) if reason.msg.contains("not a readable setting") => Ok(()),
            other => Err(format!("an unreadable setting must be refused: {other:?}").into()),
        },
        other => Err(format!("an unreadable setting must be refused: {other:?}").into()),
    }
}

/// A declared tool reaches the tool server through the same `add_dynamic_tool`
/// call the closure tools use, and its call evaluates the script's own command
/// with the model's JSON arguments.
#[tokio::test]
async fn test_plugin_host_declared_tool_registers_through_add_dynamic_tool() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;
    engine.eval_script(&tools_script()?).await?;

    let call = engine.clone();
    let tool = DynamicTool::new(
        ToolName::new("greet")?,
        "Greet someone by name.",
        json!({
            "type": "object",
            "properties": { "name": { "type": "string" } },
            "required": ["name"]
        }),
        move |arguments| {
            let call = call.clone();
            Box::pin(async move {
                let value = call
                    .eval_tool("greet", arguments, EvalClass::Tool)
                    .await
                    .map_err(|error| ToolExecutionError::other(error.to_string()))?;
                Ok(ToolOutput::text(value.to_string()))
            })
        },
    );
    let tool_server = ToolServer::new().run();
    let registered = tool.clone();

    // -- Exec
    tool_server.add_dynamic_tool(tool);
    let answer = registered.run(json!({ "name": "Ada" })).await?;

    // -- Check
    assert!(
        tool_server
            .snapshot()
            .definitions()
            .iter()
            .any(|definition| definition.name.as_str() == "greet"),
        "the declared tool must be held by the tool server"
    );
    assert_eq!(
        answer.as_text(),
        Some("\"hello, Ada!\""),
        "the call must answer the value the script computes"
    );
    Ok(())
}

/// A plugin tool is not a builtin, a closure or an MCP tool, so it resolves to an
/// unknown source — and the gate still decides it: the same
/// `enforce_authorization_for_tool_call` the turn runs denies it.
#[tokio::test]
async fn test_plugin_host_plugin_tool_call_goes_through_the_gate() -> Result<()> {
    // -- Setup & Fixtures
    let permissions = PermissionsConfig::safe_defaults(true);
    let grants = Arc::new(Mutex::new(SessionGrantCache::default()));
    let flow_context = AuthorizationFlowContext {
        ask_context: AskContext::default(),
    };
    let mut ask_hook = AlwaysDenyHook;
    let tool_call = plugin_tool_call("greet")?;

    // -- Exec
    let outcome = enforce_authorization_for_tool_call(
        &tool_call,
        ToolSource::Unknown,
        &permissions,
        grants,
        &flow_context,
        &mut ask_hook,
    )
    .await;

    // -- Check
    assert!(
        outcome.deny_reason.is_some(),
        "a plugin tool must be gated, not executed unchecked"
    );
    Ok(())
}

/// WHEN `[plugins].exec_timeout` is unset, THEN THE host SHALL bound one handler by
/// the built-in default; WHEN the config sets it, THE host SHALL bound the handler
/// by that value.
#[tokio::test]
async fn test_plugin_host_handler_deadline_reads_the_plugins_table() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let builtin = PluginHost::new(
        temp.path(),
        ToolServer::new().run(),
        Bus::default(),
        PluginConfig::default(),
    );
    let configured = PluginHost::new(
        temp.path(),
        ToolServer::new().run(),
        Bus::default(),
        PluginConfig {
            plugins: PluginsConfig {
                path: None,
                exec_timeout: Some(250),
            },
            ..PluginConfig::default()
        },
    );

    // -- Exec & Check
    assert_eq!(
        builtin.handler_timeout(),
        Duration::from_millis(defaults::PLUGIN_EXEC_TIMEOUT_MS),
        "an unset exec_timeout must answer the built-in default"
    );
    assert_eq!(
        configured.handler_timeout(),
        Duration::from_millis(250),
        "a configured exec_timeout must bound the handler"
    );
    Ok(())
}

// endregion: --- Tests

/// A plugin's `mod.nu` is loaded from its own path, so its `use` of a sibling
/// helper resolves in the plugin's directory. The session's cwd holds no helper,
/// so a load that resolved the `use` anywhere else would skip the plugin.
#[tokio::test]
async fn test_plugin_host_loads_a_plugin_that_uses_a_sibling_helper() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cwd = temp.path().join("cwd");
    let plugins = temp.path().join("plugins");
    let plugin = plugins.join("greeter");
    std::fs::create_dir_all(&cwd)?;
    std::fs::create_dir_all(&plugin)?;
    std::fs::write(
        plugin.join("helpers.nu"),
        "export def declared_tool [] { 'greet' }\n",
    )?;
    std::fs::write(plugin.join("mod.nu"), sibling_helper_script())?;
    let tool_server = ToolServer::new().run();
    let mut host = PluginHost::new(
        &cwd,
        tool_server.clone(),
        Bus::default(),
        PluginConfig::default(),
    );

    // -- Exec
    host.load(&plugins, AgentContext::default()).await;

    // -- Check
    assert!(
        tool_server
            .snapshot()
            .definitions()
            .iter()
            .any(|definition| definition.name.as_str() == "greet"),
        "the tool the sibling helper names must reach the tool server"
    );
    Ok(())
}

// region:    --- Test Support

/// A plugin whose declared tool name comes from the `helpers.nu` it `use`s.
fn sibling_helper_script() -> String {
    [
        "use helpers.nu *",
        "",
        "def plugin_manifest [] {",
        "    {",
        "        name: 'greeter'",
        "        version: '0.1.0'",
        "        capabilities: []",
        "        tools: [",
        "            {",
        "                name: (declared_tool)",
        "                description: 'Greet someone by name.'",
        "                parameters: {",
        "                    type: 'object'",
        "                    properties: { name: { type: 'string' } }",
        "                    required: ['name']",
        "                }",
        "            }",
        "        ]",
        "    }",
        "}",
        "",
        "def greet [name: string] {",
        "    $\"hello, ($name)!\"",
        "}",
        "",
    ]
    .join("\n")
}

/// A sink that keeps every line the host's `log` Decl handed it, with its level.
///
/// The buffer is one test's own, reached through a clone of the shared handle: the
/// capture needs no process-global `log` logger, so parallel tests cannot steal it
/// and the outcome does not depend on test ordering.
#[derive(Clone)]
struct CaptureSink {
    lines: Arc<Mutex<Vec<(log::Level, String)>>>,
}

impl CaptureSink {
    fn new() -> Self {
        Self {
            lines: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// The records the sink received, in the order they arrived.
    fn records(&self) -> Vec<(log::Level, String)> {
        self.lines
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

impl LogSink for CaptureSink {
    fn record_log(&self, level: log::Level, message: &str) {
        self.lines
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push((level, message.to_string()));
    }
}

/// An ask hook that answers Deny, so an undecided call fails instead of waiting
/// for a surface.
struct AlwaysDenyHook;

impl AskApprovalHook for AlwaysDenyHook {
    async fn choose(
        &mut self,
        _decision: &PermissionDecision,
        _tool_name: &str,
        _source: ToolSource,
        _args: &serde_json::Value,
        _ask_context: &AskContext,
    ) -> AskChoice {
        AskChoice::Deny
    }
}

/// A call to the plugin tool `name`.
fn plugin_tool_call(name: &str) -> Result<ToolCall> {
    Ok(ToolCall::new(
        CallId::from_wire("plugin-call"),
        ToolFunction::new(
            ToolName::new(name).map_err(|_| "a tool name must not be empty")?,
            json!({ "name": "Ada" }),
        ),
    ))
}

/// The greeter plugin's fixture: two declared tools and the commands behind them.
fn tools_script() -> Result<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("test/plugin/fixtures/plugins/tools/greeter/mod.nu");
    Ok(std::fs::read_to_string(path)?)
}

// endregion: --- Test Support
