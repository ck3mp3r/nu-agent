//! The plugin preview seam of the gate: a plugin tool whose manifest declares a
//! `preview` command is rendered by that command before authorization is
//! enforced, and its return is the card.
//!
//! Every test loads a real plugin directory through `PluginHost::load`, so the
//! map the resolver asks is the one the load built — not a fixture standing in for
//! it.

use std::path::{Path, PathBuf};

use super::*;
use crate::tools::handler::ToolSource;

// region:    --- Fixtures

/// The mermaid tool's arguments: the content the preview renders.
const DIAGRAM_ARGUMENTS: &str = r#"{"content": "graph TD; a-->b", "path": "diagram.md"}"#;

/// A plugin whose `explode` tool declares a preview command that always fails.
const FAILING_PREVIEW: &str = r#"
def plugin_manifest [] {
    {
        name: "boom"
        version: "0.1.0"
        capabilities: []
        tools: [
            {
                name: "explode"
                description: "Explode a diagram."
                preview: "explode_preview"
                parameters: { type: "object" }
            }
        ]
    }
}

def explode [] { 'boom' }

def explode_preview [] { error make { msg: "the preview broke" } }
"#;

/// A plugin whose `explode` tool declares a preview command that outlives the
/// handler deadline.
const SLOW_PREVIEW: &str = r#"
def plugin_manifest [] {
    {
        name: "boom"
        version: "0.1.0"
        capabilities: []
        tools: [
            {
                name: "explode"
                description: "Explode a diagram."
                preview: "explode_preview"
                parameters: { type: "object" }
            }
        ]
    }
}

def explode [] { 'boom' }

def explode_preview [] { sleep 300ms; 'late' }
"#;

/// The plugin directory fixture `scenario` points the host at.
fn scenario(scenario: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("test/plugin/fixtures/plugins")
        .join(scenario)
}

/// The policy that auto-allows the mermaid tool without a prompt.
fn allow_diagram_config() -> PermissionsConfig {
    let mut table = toml::value::Table::new();
    table.insert("*".to_string(), toml::Value::String("ask".to_string()));
    table.insert(
        "write_diagram".to_string(),
        toml::Value::String("allow".to_string()),
    );
    PermissionsConfig::from_toml(&toml::Value::Table(table), true)
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN the gate evaluates a plugin tool whose manifest declares a `preview`, THE
/// resolver SHALL call that command with the tool's own arguments and publish the
/// card carrying its rendering.
#[tokio::test]
async fn test_hook_permission_resolver_plugin_tool_preview_rides_the_ask_card() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let host = loaded_host(temp.path(), &scenario("mermaid")).await?;
    let (resolver, bus) = make_interactive(ask_global_with_read_allowed_config());
    let resolver = resolver.with_plugin_previews(host.previews());
    let mut permission_rx = bus.dispositions().subscribe();
    let resolver_for_task = resolver.clone();

    // -- Exec
    let resolve_task = tokio::spawn({
        let bus = bus.clone();
        let arguments = DIAGRAM_ARGUMENTS.to_string();
        async move {
            resolver_for_task
                .resolve(
                    "write_diagram",
                    &arguments,
                    None,
                    bus.dispositions(),
                    bus.facts(),
                    bus.cancel(),
                )
                .await
        }
    });

    let record = permission_rx
        .recv()
        .await
        .map_err(|_| "Expected a gate record")?;
    let PermissionRecord::Requested {
        request_id,
        shows_preview,
        preview,
        ..
    } = &record
    else {
        panic!("Expected a Requested permission record")
    };
    submit_decision(
        &resolver,
        request_id.as_str(),
        ProtocolPermissionDecision::AllowOnce,
    );
    let decision = resolve_task
        .await
        .map_err(|e| format!("resolve task panicked: {e:?}"))?;

    // -- Check
    assert_eq!(decision, PermissionDecision::Allow);
    assert!(*shows_preview, "a declared preview gives the gate a card");
    let preview = preview
        .as_deref()
        .ok_or("the card must carry the preview command's rendering")?;
    assert!(
        preview.contains("a --> b"),
        "the card must be the plugin's own rendering of the arguments, got: {preview:?}"
    );
    Ok(())
}

/// WHEN the tool's plugin declares no `preview`, THE resolver SHALL leave the card
/// empty, exactly as it did before the plugin path existed.
#[tokio::test]
async fn test_hook_permission_resolver_plugin_tool_without_preview_has_no_card() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let host = loaded_host(temp.path(), &scenario("tools")).await?;
    let (resolver, bus) = make_interactive(ask_global_with_read_allowed_config());
    let resolver = resolver.with_plugin_previews(host.previews());
    let mut permission_rx = bus.dispositions().subscribe();
    let resolver_for_task = resolver.clone();

    // -- Exec
    let resolve_task = tokio::spawn({
        let bus = bus.clone();
        async move {
            resolver_for_task
                .resolve(
                    "greet",
                    r#"{"name": "ada"}"#,
                    None,
                    bus.dispositions(),
                    bus.facts(),
                    bus.cancel(),
                )
                .await
        }
    });

    let record = permission_rx
        .recv()
        .await
        .map_err(|_| "Expected a gate record")?;
    let PermissionRecord::Requested {
        request_id,
        shows_preview,
        preview,
        ..
    } = &record
    else {
        panic!("Expected a Requested permission record")
    };
    submit_decision(
        &resolver,
        request_id.as_str(),
        ProtocolPermissionDecision::AllowOnce,
    );
    let decision = resolve_task
        .await
        .map_err(|e| format!("resolve task panicked: {e:?}"))?;

    // -- Check
    assert_eq!(decision, PermissionDecision::Allow);
    assert!(
        !shows_preview && preview.is_none(),
        "a tool that declares no preview carries no card: {record:?}"
    );
    Ok(())
}

/// IF the preview command fails, THEN THE resolver SHALL publish no card and the
/// gate SHALL still run.
#[tokio::test]
async fn test_hook_permission_resolver_failing_preview_leaves_the_gate_running() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let plugins = written_plugin(temp.path(), FAILING_PREVIEW)?;
    let host = loaded_host(temp.path(), &plugins).await?;
    let (resolver, bus) = make_interactive(ask_global_with_read_allowed_config());
    let resolver = resolver.with_plugin_previews(host.previews());
    let mut permission_rx = bus.dispositions().subscribe();
    let resolver_for_task = resolver.clone();

    // -- Exec
    let resolve_task = tokio::spawn({
        let bus = bus.clone();
        async move {
            resolver_for_task
                .resolve(
                    "explode",
                    "{}",
                    None,
                    bus.dispositions(),
                    bus.facts(),
                    bus.cancel(),
                )
                .await
        }
    });

    let record = permission_rx
        .recv()
        .await
        .map_err(|_| "a failing preview must still prompt")?;
    let PermissionRecord::Requested {
        request_id,
        shows_preview,
        preview,
        ..
    } = &record
    else {
        panic!("Expected a Requested permission record")
    };
    submit_decision(
        &resolver,
        request_id.as_str(),
        ProtocolPermissionDecision::AllowOnce,
    );
    let decision = resolve_task
        .await
        .map_err(|e| format!("resolve task panicked: {e:?}"))?;

    // -- Check
    assert_eq!(decision, PermissionDecision::Allow);
    assert!(
        !shows_preview && preview.is_none(),
        "a preview that fails leaves no card: {record:?}"
    );
    Ok(())
}

/// IF the preview command outlives the handler deadline, THEN THE resolver SHALL
/// publish no card and the gate SHALL still run.
#[tokio::test]
async fn test_hook_permission_resolver_slow_preview_leaves_the_gate_running() -> Result<()> {
    // -- Setup & Fixtures: a preview that sleeps far past a 30ms deadline.
    let temp = tempfile::tempdir()?;
    let plugins = written_plugin(temp.path(), SLOW_PREVIEW)?;
    let config = PluginConfig {
        plugins: PluginsConfig {
            exec_timeout: Some(30),
            ..PluginsConfig::default()
        },
        ..PluginConfig::default()
    };
    let host = loaded_host_on(Bus::default(), temp.path(), &plugins, config).await?;
    let (resolver, bus) = make_interactive(ask_global_with_read_allowed_config());
    let resolver = resolver.with_plugin_previews(host.previews());
    let mut permission_rx = bus.dispositions().subscribe();
    let resolver_for_task = resolver.clone();

    // -- Exec
    let resolve_task = tokio::spawn({
        let bus = bus.clone();
        async move {
            resolver_for_task
                .resolve(
                    "explode",
                    "{}",
                    None,
                    bus.dispositions(),
                    bus.facts(),
                    bus.cancel(),
                )
                .await
        }
    });

    let record = permission_rx
        .recv()
        .await
        .map_err(|_| "a timed-out preview must still prompt")?;
    let PermissionRecord::Requested {
        request_id,
        shows_preview,
        preview,
        ..
    } = &record
    else {
        panic!("Expected a Requested permission record")
    };
    submit_decision(
        &resolver,
        request_id.as_str(),
        ProtocolPermissionDecision::AllowOnce,
    );
    let decision = resolve_task
        .await
        .map_err(|e| format!("resolve task panicked: {e:?}"))?;

    // -- Check
    assert_eq!(decision, PermissionDecision::Allow);
    assert!(
        !shows_preview && preview.is_none(),
        "a preview that times out leaves no card: {record:?}"
    );
    Ok(())
}

/// WHEN the policy auto-resolves the call, THE card SHALL still be published: the
/// auto-resolved record carries the same rendering the ask path would show.
#[tokio::test]
async fn test_hook_permission_resolver_auto_resolved_carries_the_plugin_preview() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let host = loaded_host(temp.path(), &scenario("mermaid")).await?;
    let (resolver, bus) = make_interactive(allow_diagram_config());
    let resolver = resolver.with_plugin_previews(host.previews());
    let mut permission_rx = bus.dispositions().subscribe();

    // -- Exec
    let decision = resolver
        .resolve(
            "write_diagram",
            DIAGRAM_ARGUMENTS,
            None,
            bus.dispositions(),
            bus.facts(),
            bus.cancel(),
        )
        .await;

    // -- Check
    assert_eq!(decision, PermissionDecision::Allow);
    let records = drain(&mut permission_rx);
    let resolved = records
        .iter()
        .find_map(|record| match record {
            PermissionRecord::AutoResolved {
                shows_preview,
                preview,
                ..
            } => Some((shows_preview, preview)),
            _ => None,
        })
        .ok_or_else(|| format!("expected an AutoResolved permission record: {records:?}"))?;
    assert!(*resolved.0, "the auto-resolved card claims a preview");
    let preview = resolved
        .1
        .as_deref()
        .ok_or("the auto-resolved card must carry the plugin's rendering")?;
    assert!(
        preview.contains("a --> b"),
        "the auto-resolved card must be the plugin's own rendering, got: {preview:?}"
    );
    Ok(())
}

/// WHEN a plugin preview command outruns its draw deadline, THE gate SHALL publish
/// the record a call that draws no card publishes — no card, still prompting and
/// settling — whatever source the call comes from.
#[tokio::test]
async fn test_hook_permission_resolver_preview_draw_timeout_matches_a_no_card_call() -> Result<()> {
    // -- Setup & Fixtures: the plugin whose preview outlives the deadline, and one
    // MCP tool, so all three no-card sources can be gated.
    let temp = tempfile::tempdir()?;
    let plugins = written_plugin(temp.path(), SLOW_PREVIEW)?;
    let config = PluginConfig {
        plugins: PluginsConfig {
            exec_timeout: Some(30),
            ..PluginsConfig::default()
        },
        ..PluginConfig::default()
    };
    let host = loaded_host_on(Bus::default(), temp.path(), &plugins, config).await?;
    let registry = McpToolRegistry::from_tools([McpToolDefinition {
        server: "srv".to_string(),
        name: "mcp__srv__ping".to_string(),
        raw_name: "ping".to_string(),
        description: None,
        parameters: None,
    }])
    .map_err(|error| format!("should build the MCP registry: {error}"))?;
    registry.set_server_enabled("srv", true)?;
    let (resolver, bus) = make_interactive_with_mcp_registry(
        ask_global_with_read_allowed_config(),
        Arc::new(registry),
    );
    let resolver = resolver.with_plugin_previews(host.previews());
    let mut permission_rx = bus.dispositions().subscribe();
    let resolver_for_task = resolver.clone();

    // -- Exec: one task gates the three calls in turn; each is decided as it asks.
    let arms = [("explode", "{}"), ("nu", "{}"), ("mcp__srv__ping", "{}")];
    let resolve_task = tokio::spawn({
        let bus = bus.clone();
        async move {
            let (dispositions, facts, cancel) = (bus.dispositions(), bus.facts(), bus.cancel());
            let mut decisions = Vec::new();
            for (tool, arguments) in arms {
                let decision = resolver_for_task
                    .resolve(tool, arguments, None, dispositions, facts, cancel)
                    .await;
                decisions.push((tool, decision));
            }
            decisions
        }
    });

    let mut records = Vec::new();
    while records.len() < arms.len() {
        let Ok(record) = permission_rx.recv().await else {
            return Err("every no-card call must still prompt".into());
        };
        let PermissionRecord::Requested { request_id, .. } = &record else {
            // The settle records ride this lane too; only an ask carries a card.
            continue;
        };
        let allow = ProtocolPermissionDecision::AllowOnce;
        submit_decision(&resolver, request_id.as_str(), allow);
        records.push(record);
    }
    let decisions = resolve_task.await?;

    // -- Check: one card rule holds for all three, and each control names its arm.
    for record in &records {
        let PermissionRecord::Requested {
            shows_preview,
            preview,
            call,
            ..
        } = record
        else {
            return Err(format!("every record must be Requested: {record:?}").into());
        };
        assert!(
            !shows_preview && preview.is_none(),
            "a timed-out preview publishes the record a no-card call publishes: {record:?}"
        );
        match call.name.0.as_str() {
            "nu" => assert_eq!(
                call.source,
                ToolSource::Builtin,
                "the builtin control carries the arm its name classifies to"
            ),
            "mcp__srv__ping" => assert_eq!(
                call.source,
                ToolSource::Mcp,
                "the MCP control carries the arm its name classifies to"
            ),
            _ => {}
        }
    }
    for (tool, decision) in &decisions {
        assert_eq!(
            decision,
            &PermissionDecision::Allow,
            "`{tool}` must still be allowed"
        );
    }
    Ok(())
}

// endregion: --- Tests
