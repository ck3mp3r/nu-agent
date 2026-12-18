use super::LlmVisibleTools;
use crate::config::PluginConfig;
use crate::tools::authz::{PermissionsConfig, ToolVisibility};
use crate::tools::handler::McpToolRegistry;
use crate::types::{EmptyToolName, ToolDefinition, ToolName};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// Helper: creates a `ToolDefinition` with a given name and minimal schema.
fn tool_def(name: &str) -> core::result::Result<ToolDefinition, EmptyToolName> {
    Ok(ToolDefinition {
        annotations: crate::types::ToolAnnotations::default(),
        name: ToolName::new(name)?,
        description: format!("tool {name}"),
        parameters: serde_json::json!({"type": "object"}),
    })
}

/// An empty MCP registry (no MCP tools).
fn empty_mcp_registry() -> McpToolRegistry {
    McpToolRegistry::empty()
}

/// WHAT a run's LLM is offered, read from its rules and its surface.
///
/// The filter is the one `LlmVisibleTools::llm_visible` applies to the turn's
/// tool list, so a case pins what the model can reach in that mode.
#[test]
fn llm_visible_visibility_table() -> Result<()> {
    // -- Setup & Fixtures
    type Case = (
        &'static str,
        &'static str,
        ToolVisibility,
        Vec<&'static str>,
        Vec<&'static str>,
    );
    let cases: Vec<Case> = vec![
        (
            "deny-excluded hides denied tools",
            r#"
"*" = "ask"
shell = "deny"
"#,
            ToolVisibility::DenyExcluded,
            vec!["read", "shell", "edit"],
            vec!["read", "edit"],
        ),
        (
            "deny-excluded shows ask tools",
            r#"
"*" = "ask"
"#,
            ToolVisibility::DenyExcluded,
            vec!["read", "shell"],
            vec!["read", "shell"],
        ),
        (
            "deny-excluded hides all but the allowed under a global deny",
            r#"
"*" = "deny"
read = "allow"
"#,
            ToolVisibility::DenyExcluded,
            vec!["read", "shell", "edit"],
            vec!["read"],
        ),
        (
            "headless offers only the allowed tools",
            r#"
"*" = "ask"
read = "allow"
"#,
            ToolVisibility::AllowOnly,
            vec!["read", "nu", "edit"],
            vec!["read"],
        ),
        (
            "headless offers nothing under a global ask",
            r#"
"*" = "ask"
"#,
            ToolVisibility::AllowOnly,
            vec!["read", "nu"],
            vec![],
        ),
    ];

    // -- Exec & Check
    for (name, toml_src, visibility, tool_names, expected) in cases {
        let tools: Vec<ToolDefinition> = tool_names
            .iter()
            .map(|tool_name| tool_def(tool_name))
            .collect::<core::result::Result<_, _>>()?;
        let registry = empty_mcp_registry();
        let plugin_config = PluginConfig {
            permissions: Some(toml::from_str(toml_src)?),
            ..PluginConfig::default()
        };
        let permissions = PermissionsConfig::from_plugin_config(&plugin_config, true, visibility);

        let visible = tools.llm_visible(&registry, &permissions);
        let names: Vec<&str> = visible.iter().map(|t| t.name.as_str()).collect();

        assert_eq!(names, expected, "case '{name}': visible tool names");
    }
    Ok(())
}
