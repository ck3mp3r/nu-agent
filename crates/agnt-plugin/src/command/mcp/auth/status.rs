use std::time::{SystemTime, UNIX_EPOCH};

use nu_plugin::{EngineInterface, EvaluatedCall, PluginCommand, SimplePluginCommand};
use nu_protocol::{Category, Example, LabeledError, Signature, Value};

use agnt_runtime::config::vault::{Vault, VaultProbes};
use agnt_runtime::tools::mcp::config::McpConfig;
use agnt_runtime::utils::process_env;

use crate::command::logging::{environment_level, install_logging};
use crate::plugin::AgentPlugin;
use crate::view::McpAuthView;

pub struct AgentAuthMcpStatus;

impl Default for AgentAuthMcpStatus {
    fn default() -> Self {
        Self
    }
}

impl SimplePluginCommand for AgentAuthMcpStatus {
    type Plugin = AgentPlugin;

    fn name(&self) -> &str {
        "agent mcp auth status"
    }

    fn description(&self) -> &str {
        "Show authentication status for all configured MCP servers"
    }

    fn extra_description(&self) -> &str {
        "Displays a table with one row per configured MCP server showing the \
         auth type and current authentication status. For OAuth servers, the \
         status indicates whether a valid token is stored, an expired token \
         exists (will be refreshed on next use), or login is needed."
    }

    fn search_terms(&self) -> Vec<&str> {
        vec!["auth", "status", "mcp", "oauth", "credentials", "list"]
    }

    fn examples(&self) -> Vec<Example<'_>> {
        vec![Example {
            description: "Show authentication status for all MCP servers",
            example: "agent mcp auth status",
            result: None,
        }]
    }

    fn signature(&self) -> Signature {
        Signature::build(PluginCommand::name(self)).category(Category::Experimental)
    }

    fn run(
        &self,
        _plugin: &AgentPlugin,
        _engine: &EngineInterface,
        call: &EvaluatedCall,
        _input: &Value,
    ) -> Result<Value, LabeledError> {
        install_logging(None, environment_level(), call.head)?;
        let result = (|| -> Result<Value, LabeledError> {
            // 1. Load MCP config
            let plugin_config = agnt_runtime::config::PluginConfig::load_bootstrap()
                .map_err(|e| LabeledError::new(format!("Failed to load config.toml: {e}")))?;
            let mcp_config = McpConfig::from_toml_config(&plugin_config).map_err(|msg| {
                LabeledError::new("Failed to load MCP config").with_label(msg, call.head)
            })?;

            // 2. Construct the vault
            let application_paths = agnt_runtime::config::Paths::resolve_from_config_or_default()
                .map_err(|e| {
                LabeledError::new(format!("Failed to resolve application paths: {e}"))
            })?;
            let vault = Vault::auto_select(
                &process_env(),
                &application_paths.secrets_path,
                VaultProbes::default(),
            )
            .map_err(|e| LabeledError::new(e.to_string()))?;

            // 3. Build status rows
            let mut rows: Vec<Value> = Vec::new();
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);

            for server in &mcp_config.mcp {
                let creds = vault.get_mcp_credentials(&server.name).unwrap_or(None);
                let auth_type = server.auth.label();
                let status = server.auth.status(creds.as_ref(), now);

                let record = nu_protocol::record! {
                    "server" => Value::string(&server.name, call.head),
                    "auth_type" => Value::string(auth_type, call.head),
                    "status" => Value::string(status, call.head),
                };

                rows.push(Value::record(record, call.head));
            }

            Ok(Value::list(rows, call.head))
        })();
        agnt_runtime::logging::LogStore::flush_process_ring();
        result
    }
}
