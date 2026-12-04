//! The plugin manifest contract: the declared record parses into kernel data,
//! round-trips through JSON, and rejects a capability it does not know.

use std::str::FromStr;

use super::{PluginCapability, PluginCommandSummary, PluginManifest};
use crate::test_support::Result;

// region:    --- Fixtures

/// The record a plugin declaring two tools, one slash command, plus an
/// `on_prompt` and an `on_turn_completed` handler returns — the shape
/// `tools.nu` returns.
const DECLARED: &str = r#"{
    "name": "greeter",
    "version": "0.1.0",
    "capabilities": ["on_prompt", "on_turn_completed"],
    "tools": [
        {
            "name": "greet",
            "description": "Greet someone by name.",
            "parameters": {
                "type": "object",
                "properties": { "name": { "type": "string", "description": "The name to greet." } },
                "required": ["name"]
            }
        },
        {
            "name": "add",
            "description": "Add two integers.",
            "parameters": {
                "type": "object",
                "properties": { "x": { "type": "integer" }, "y": { "type": "integer" } },
                "required": ["x", "y"]
            }
        }
    ],
    "commands": [
        {
            "name": "hello",
            "description": "Start the conversation with a greeting.",
            "instruction": "Greet the user by name before answering their question.",
            "tools": ["greet"]
        }
    ]
}"#;

/// Every capability with the wire name a manifest declares for it.
const WIRE_NAMES: [(PluginCapability, &str); 20] = [
    (PluginCapability::OnPrompt, "on_prompt"),
    (PluginCapability::OnTurnStarted, "on_turn_started"),
    (PluginCapability::OnTurnCompleted, "on_turn_completed"),
    (PluginCapability::OnToolStarted, "on_tool_started"),
    (PluginCapability::OnToolCompleted, "on_tool_completed"),
    (PluginCapability::OnSessionStarted, "on_session_started"),
    (PluginCapability::OnSessionEnded, "on_session_ended"),
    (
        PluginCapability::OnPermissionRequested,
        "on_permission_requested",
    ),
    (
        PluginCapability::OnPermissionDecisionTimedOut,
        "on_permission_decision_timed_out",
    ),
    (
        PluginCapability::OnPermissionDecisionSubmitted,
        "on_permission_decision_submitted",
    ),
    (
        PluginCapability::OnPermissionDecisionIgnored,
        "on_permission_decision_ignored",
    ),
    (
        PluginCapability::OnPermissionRequestCancelled,
        "on_permission_request_cancelled",
    ),
    (
        PluginCapability::OnPermissionAutoResolved,
        "on_permission_auto_resolved",
    ),
    (
        PluginCapability::OnCompactionStarted,
        "on_compaction_started",
    ),
    (
        PluginCapability::OnCompactionCompleted,
        "on_compaction_completed",
    ),
    (PluginCapability::OnCompactionFailed, "on_compaction_failed"),
    (PluginCapability::OnAgentSwitched, "on_agent_switched"),
    (PluginCapability::OnModelSwitched, "on_model_switched"),
    (PluginCapability::OnAgentStarted, "on_agent_started"),
    (PluginCapability::OnAgentStopped, "on_agent_stopped"),
];

// endregion: --- Fixtures

// region:    --- Tests

/// The declared capability set parses into the variants its wire names name, and
/// each declared tool keeps its name, its description and its JSON schema.
#[test]
fn test_plugin_manifest_parse_yields_the_declared_capabilities_and_tools() -> Result<()> {
    // -- Setup & Fixtures
    let declared = serde_json::from_str::<PluginManifest>(DECLARED)
        .map_err(|error| format!("the declared manifest must parse: {error}"))?;

    // -- Exec
    let parsed = vec![
        PluginCapability::OnPrompt,
        PluginCapability::OnTurnCompleted,
    ];

    // -- Check
    assert_eq!(declared.name, "greeter", "the declared name must survive");
    assert_eq!(
        declared.version, "0.1.0",
        "the declared version must survive"
    );
    assert_eq!(
        declared.capabilities, parsed,
        "the declared capability set must parse in declaration order"
    );
    for (capability, name) in WIRE_NAMES {
        assert_eq!(
            PluginCapability::from_str(name),
            Ok(capability),
            "'{name}' must parse to {capability:?}"
        );
    }

    let names: Vec<&str> = declared
        .tools
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec!["greet", "add"],
        "every declared tool must parse"
    );
    let greet = declared
        .tools
        .first()
        .ok_or("the greeter must declare `greet`")?;
    assert_eq!(greet.description, "Greet someone by name.");
    assert_eq!(greet.parameters["type"], serde_json::json!("object"));
    assert_eq!(
        greet.parameters["properties"]["name"]["type"],
        serde_json::json!("string"),
        "the nested parameter schema must survive the parse"
    );
    assert_eq!(
        greet.parameters["required"],
        serde_json::json!(["name"]),
        "the required list must survive the parse"
    );

    let names: Vec<&str> = declared
        .commands
        .iter()
        .map(|command| command.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec!["hello"],
        "every declared command must parse in declaration order"
    );
    let hello = declared
        .commands
        .first()
        .ok_or("the greeter must declare `hello`")?;
    assert_eq!(
        hello.description, "Start the conversation with a greeting.",
        "the declared command description must survive"
    );
    assert_eq!(
        hello.instruction, "Greet the user by name before answering their question.",
        "the declared command instruction must survive"
    );
    assert_eq!(
        hello.tools,
        vec!["greet"],
        "the declared command tool names must survive"
    );
    Ok(())
}

/// The manifest is pure data: it serializes to JSON and deserializes back to an
/// equal value, and the text still carries the wire names a manifest declares.
#[test]
fn test_plugin_manifest_manifest_round_trips_through_json() -> Result<()> {
    // -- Setup & Fixtures
    let manifest = serde_json::from_str::<PluginManifest>(DECLARED)
        .map_err(|error| format!("the declared manifest must parse: {error}"))?;
    let declared = serde_json::from_str::<serde_json::Value>(DECLARED)
        .map_err(|error| format!("the declared manifest must be JSON: {error}"))?;

    // -- Exec
    let text = serde_json::to_string(&manifest)
        .map_err(|error| format!("the manifest must serialize: {error}"))?;
    let again = serde_json::from_str::<PluginManifest>(&text)
        .map_err(|error| format!("the serialized manifest must parse: {error}"))?;
    let raw = serde_json::from_str::<serde_json::Value>(&text)
        .map_err(|error| format!("the serialized manifest must be JSON: {error}"))?;

    // -- Check
    assert_eq!(again, manifest, "a round trip must yield the same manifest");
    assert_eq!(
        raw["capabilities"],
        serde_json::json!(["on_prompt", "on_turn_completed"]),
        "the round trip must carry the declared wire names"
    );
    assert_eq!(
        raw["tools"][0]["name"],
        serde_json::json!("greet"),
        "the round trip must carry every declared tool"
    );
    assert_eq!(
        raw["commands"][0]["name"],
        serde_json::json!("hello"),
        "the round trip must carry every declared command"
    );
    assert_eq!(
        raw["commands"][0]["tools"],
        serde_json::json!(["greet"]),
        "the round trip must carry the command's advertised tools"
    );
    assert_eq!(
        raw, declared,
        "the round trip must serialize back to the identical JSON"
    );
    Ok(())
}

/// The command summary is pure data: it serializes to JSON and deserializes back
/// to an equal value, carrying the label and the sentence a surface lists beside
/// it and nothing else.
#[test]
fn test_plugin_command_summary_round_trips_through_json() -> Result<()> {
    // -- Setup & Fixtures
    let summary = PluginCommandSummary {
        name: "weather".to_string(),
        description: "Report the current weather for one city.".to_string(),
    };

    // -- Exec
    let text = serde_json::to_string(&summary)
        .map_err(|error| format!("the summary must serialize: {error}"))?;
    let again = serde_json::from_str::<PluginCommandSummary>(&text)
        .map_err(|error| format!("the serialized summary must parse: {error}"))?;
    let raw = serde_json::from_str::<serde_json::Value>(&text)
        .map_err(|error| format!("the serialized summary must be JSON: {error}"))?;

    // -- Check
    assert_eq!(again, summary, "a round trip must yield the same summary");
    assert_eq!(
        raw,
        serde_json::json!({
            "name": "weather",
            "description": "Report the current weather for one city.",
        }),
        "the round trip must carry exactly the label and its description"
    );
    Ok(())
}

/// A plugin authored before the manifest carried commands still loads: an absent
/// `commands` key declares no command, while an absent `tools` key stays a load
/// failure — the default covers `commands` and nothing else.
#[test]
fn test_plugin_manifest_parse_defaults_an_absent_commands_list() -> Result<()> {
    // -- Setup & Fixtures
    let undeclared = r#"{
        "name": "legacy",
        "version": "0.1.0",
        "capabilities": ["on_prompt"],
        "tools": []
    }"#;
    let without_tools = r#"{
        "name": "truncated",
        "version": "0.1.0",
        "capabilities": ["on_prompt"],
        "commands": []
    }"#;

    // -- Exec
    let manifest = serde_json::from_str::<PluginManifest>(undeclared)
        .map_err(|error| format!("a manifest without `commands` must parse: {error}"))?;
    let truncated = serde_json::from_str::<PluginManifest>(without_tools);

    // -- Check
    assert!(
        manifest.commands.is_empty(),
        "an absent `commands` key must declare no command"
    );
    assert!(
        truncated.is_err(),
        "an absent `tools` key must stay a load failure"
    );
    Ok(())
}

/// A declared capability name that matches no variant is an error, both through
/// the text parse and through the JSON a manifest arrives in.
#[test]
fn test_plugin_capability_parse_rejects_an_unknown_name() -> Result<()> {
    // -- Setup & Fixtures
    let unknown = "telepathy";
    let declared = r#"{
        "name": "broken",
        "version": "0.1.0",
        "capabilities": ["telepathy"],
        "tools": []
    }"#;

    // -- Exec
    let parsed = PluginCapability::from_str(unknown);
    let manifest = serde_json::from_str::<PluginManifest>(declared);

    // -- Check
    assert!(parsed.is_err(), "'{unknown}' must not name a capability");
    assert!(
        manifest.is_err(),
        "a manifest declaring '{unknown}' must not parse"
    );
    Ok(())
}

/// The retired wires name no capability: each renamed variant answers its
/// past-tense wire name only, so a manifest still declaring the old one fails.
#[test]
fn test_plugin_capability_parse_rejects_the_retired_wire_names() -> Result<()> {
    // -- Setup & Fixtures
    let retired = [
        "on_turn_complete",
        "on_agent_start",
        "on_agent_stop",
        "on-turn-complete",
        "on-agent-start",
        "on-agent-stop",
    ];

    // -- Exec & Check
    for name in retired {
        assert!(
            PluginCapability::from_str(name).is_err(),
            "the retired wire '{name}' must not name a capability"
        );
    }
    Ok(())
}

/// The `tool` wire name names no capability: the manifest's `tools` list declares
/// the tools on its own, so a manifest still declaring the capability fails
/// instead of loading a capability that gates nothing.
#[test]
fn test_plugin_capability_parse_rejects_the_tool_wire_name() -> Result<()> {
    // -- Setup & Fixtures
    let declared = r#"{
        "name": "broken",
        "version": "0.1.0",
        "capabilities": ["tool"],
        "tools": []
    }"#;

    // -- Exec
    let parsed = PluginCapability::from_str("tool");
    let manifest = serde_json::from_str::<PluginManifest>(declared);

    // -- Check
    let error = parsed.err().ok_or("'tool' must not name a capability")?;
    assert_eq!(error.to_string(), "`tool` names no plugin capability");
    assert!(
        manifest.is_err(),
        "a manifest declaring 'tool' must not parse"
    );
    Ok(())
}

/// WHEN a tool declares a `preview`, THE parse SHALL carry the command on that
/// tool; WHEN another tool declares none, THE parse SHALL carry no preview for it.
#[test]
fn test_plugin_manifest_parse_yields_the_declared_preview() -> Result<()> {
    // -- Setup & Fixtures
    let declared = r#"{
        "name": "diagram",
        "version": "0.1.0",
        "capabilities": [],
        "tools": [
            {
                "name": "write_diagram",
                "description": "Write a diagram.",
                "parameters": { "type": "object" },
                "preview": "write_diagram_preview"
            },
            {
                "name": "read_diagram",
                "description": "Read a diagram.",
                "parameters": { "type": "object" }
            }
        ]
    }"#;

    // -- Exec
    let manifest = serde_json::from_str::<PluginManifest>(declared)
        .map_err(|error| format!("the declared manifest must parse: {error}"))?;

    // -- Check
    let writer = manifest
        .tools
        .first()
        .ok_or("the manifest must declare `write_diagram`")?;
    assert_eq!(
        writer.preview.as_deref(),
        Some("write_diagram_preview"),
        "the declared preview command must survive the parse"
    );
    let reader = manifest
        .tools
        .get(1)
        .ok_or("the manifest must declare `read_diagram`")?;
    assert_eq!(
        reader.preview, None,
        "a tool that declares no `preview` must parse to no preview"
    );
    Ok(())
}

/// The preview is pure data: it survives a round trip through JSON unchanged, and a
/// tool that declares none carries no `preview` key at all — the field is absent, not
/// null, so a manifest without one round-trips to the text it arrived as.
#[test]
fn test_plugin_manifest_preview_round_trips_through_json() -> Result<()> {
    // -- Setup & Fixtures
    let declared = r#"{
        "name": "diagram",
        "version": "0.1.0",
        "capabilities": [],
        "tools": [
            {
                "name": "write_diagram",
                "description": "Write a diagram.",
                "parameters": { "type": "object" },
                "preview": "write_diagram_preview"
            },
            {
                "name": "read_diagram",
                "description": "Read a diagram.",
                "parameters": { "type": "object" }
            }
        ]
    }"#;
    let manifest = serde_json::from_str::<PluginManifest>(declared)
        .map_err(|error| format!("the declared manifest must parse: {error}"))?;

    // -- Exec
    let text = serde_json::to_string(&manifest)
        .map_err(|error| format!("the manifest must serialize: {error}"))?;
    let again = serde_json::from_str::<PluginManifest>(&text)
        .map_err(|error| format!("the serialized manifest must parse: {error}"))?;
    let raw = serde_json::from_str::<serde_json::Value>(&text)
        .map_err(|error| format!("the serialized manifest must be JSON: {error}"))?;

    // -- Check
    assert_eq!(again, manifest, "a round trip must yield the same manifest");
    assert_eq!(
        raw["tools"][0]["preview"],
        serde_json::json!("write_diagram_preview"),
        "the round trip must carry the declared preview command"
    );
    assert_eq!(
        raw["tools"][1].get("preview"),
        None,
        "a tool that declares no preview must carry no `preview` key"
    );
    Ok(())
}

// endregion: --- Tests
