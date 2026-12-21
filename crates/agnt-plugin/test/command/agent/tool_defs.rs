use agnt_runtime::config::Config;
use agnt_runtime::conversation::builder::{AgentRuntimeBuilder, builtin_tool_definitions};
use agnt_runtime::types::{ToolAnnotations, ToolDefinition, ToolName};
use serde_json::json;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn builtin_tool_registration_contains_exact_unprefixed_names() -> Result<()> {
    let names = builtin_tool_definitions()?
        .into_iter()
        .map(|tool| tool.name)
        .collect::<Vec<_>>();

    assert_eq!(
        names,
        vec!["read", "edit", "skill", "http", "grep", "glob", "nu", "ast"]
    );
    Ok(())
}

#[test]
fn builtin_tool_registration_explicitly_rejects_prefixed_names() -> Result<()> {
    let names = builtin_tool_definitions()?
        .into_iter()
        .map(|tool| tool.name)
        .collect::<Vec<_>>();

    assert!(!names.iter().any(|name| name.starts_with("fs__")));
    assert!(!names.iter().any(|name| name.starts_with("tool__")));
    Ok(())
}

#[test]
fn builtin_edit_definition_uses_mode_and_operation_contract_with_compat_fields() -> Result<()> {
    let edit = builtin_tool_definitions()?
        .into_iter()
        .find(|tool| tool.name == "edit")
        .ok_or("should have edit tool definition")?;

    let required = edit.parameters["required"]
        .as_array()
        .ok_or("should have required array")?
        .iter()
        .filter_map(|v| v.as_str())
        .collect::<Vec<_>>();
    assert_eq!(required, vec!["path", "operation"]);

    assert_eq!(edit.parameters["properties"]["mode"]["enum"][0], "preview");
    assert_eq!(edit.parameters["properties"]["mode"]["enum"][1], "apply");

    let op_types = &edit.parameters["properties"]["operation"]["properties"]["type"]["enum"];
    assert_eq!(op_types[0], "search_replace");
    assert_eq!(op_types[1], "create");
    Ok(())
}

// --- Tool assembly tests: peer tool definition injection ---

#[test]
fn peer_tools_absent_when_none_injected() -> Result<()> {
    let closure_registry = agnt_runtime::tools::closure::ClosureRegistry::default();
    let agents_config = agnt_runtime::config::AgentsConfig::default();
    let cwd = std::path::Path::new("/tmp");
    let builder = AgentRuntimeBuilder::new(
        &Config::default(),
        cwd.to_path_buf(),
        cwd.to_path_buf(),
        agnt_runtime::bus::Bus::default(),
    );
    let mcp = builder.defer_mcp(&[], None);

    let assembly = builder.assemble(&mcp, &closure_registry, &agents_config, Vec::new())?;

    let names: Vec<&str> = assembly
        .tool_definitions
        .iter()
        .map(|t| t.name.as_str())
        .collect();

    assert!(
        !names.contains(&"agent_list"),
        "agent_list must be absent when A2A disabled, got: {names:?}"
    );
    assert!(
        !names.contains(&"agent_getCard"),
        "agent_getCard must be absent when A2A disabled, got: {names:?}"
    );
    assert!(
        !names.contains(&"tasks_send"),
        "tasks_send must be absent when A2A disabled, got: {names:?}"
    );
    assert!(
        !names.contains(&"tasks_get"),
        "tasks_get must be absent when A2A disabled, got: {names:?}"
    );
    assert!(
        !names.contains(&"tasks_cancel"),
        "tasks_cancel must be absent when A2A disabled, got: {names:?}"
    );
    assert!(
        !names.contains(&"tasks_list"),
        "tasks_list must be absent when A2A disabled, got: {names:?}"
    );

    // Baseline must also be clean
    let baseline_names: Vec<&str> = assembly
        .baseline_tool_definitions
        .iter()
        .map(|t| t.name.as_str())
        .collect();

    assert!(
        !baseline_names.contains(&"agent_list"),
        "agent_list must be absent from baseline when A2A disabled"
    );
    Ok(())
}

#[test]
fn peer_tools_present_when_injected() -> Result<()> {
    let closure_registry = agnt_runtime::tools::closure::ClosureRegistry::default();
    let agents_config = agnt_runtime::config::AgentsConfig::default();
    let cwd = std::path::Path::new("/tmp");
    let builder = AgentRuntimeBuilder::new(
        &Config::default(),
        cwd.to_path_buf(),
        cwd.to_path_buf(),
        agnt_runtime::bus::Bus::default(),
    );
    let mcp = builder.defer_mcp(&[], None);
    let peer_definitions = peer_definitions(&["tasks_send", "tasks_get", "tasks_list"])?;

    let assembly = builder.assemble(&mcp, &closure_registry, &agents_config, peer_definitions)?;

    let names: Vec<&str> = assembly
        .tool_definitions
        .iter()
        .map(|t| t.name.as_str())
        .collect();

    assert!(
        names.contains(&"tasks_send"),
        "tasks_send must be present when injected, got: {names:?}"
    );
    assert!(
        names.contains(&"tasks_get"),
        "tasks_get must be present when injected, got: {names:?}"
    );
    assert!(
        names.contains(&"tasks_list"),
        "tasks_list must be present when injected, got: {names:?}"
    );

    // Injected definitions land after the builtins, in the order provided.
    let builtin_count = builtin_tool_definitions()?.len();
    assert_eq!(
        names[builtin_count..builtin_count + 3].to_vec(),
        vec!["tasks_send", "tasks_get", "tasks_list"]
    );

    // Baseline must also have them
    let baseline_names: Vec<&str> = assembly
        .baseline_tool_definitions
        .iter()
        .map(|t| t.name.as_str())
        .collect();

    assert!(
        baseline_names.contains(&"tasks_list"),
        "tasks_list must be in baseline when injected"
    );
    Ok(())
}

// -- Test Support

/// Synthesized peer tool definitions: the assembly only passes them through.
fn peer_definitions(names: &[&str]) -> Result<Vec<ToolDefinition>> {
    names
        .iter()
        .map(|name| {
            Ok(ToolDefinition {
                annotations: ToolAnnotations::default(),
                name: ToolName::new(*name)?,
                description: format!("{name} peer tool"),
                parameters: json!({
                    "type": "object",
                    "properties": {},
                }),
            })
        })
        .collect()
}
