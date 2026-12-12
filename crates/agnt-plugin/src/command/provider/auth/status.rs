use nu_plugin::{EngineInterface, EvaluatedCall, PluginCommand, SimplePluginCommand};
use nu_protocol::{Category, Example, LabeledError, Signature, Value};

use agnt_runtime::config::copilot_tokens::read_copilot_token_record;
use agnt_runtime::config::vault::{CredentialType, Vault, VaultProbes};
use agnt_runtime::utils::process_env;

use crate::command::logging::{environment_level, install_logging};
use crate::plugin::AgentPlugin;

pub struct AgentProviderAuthStatus;

impl Default for AgentProviderAuthStatus {
    fn default() -> Self {
        Self
    }
}

impl SimplePluginCommand for AgentProviderAuthStatus {
    type Plugin = AgentPlugin;

    fn name(&self) -> &str {
        "agent provider auth status"
    }

    fn description(&self) -> &str {
        "Show stored credentials for all LLM providers"
    }

    fn extra_description(&self) -> &str {
        "Displays a table with one row per stored provider credential showing the \
         credential type (api_key or oauth) and, for OAuth, the expiry timestamp."
    }

    fn search_terms(&self) -> Vec<&str> {
        vec![
            "auth",
            "status",
            "provider",
            "credentials",
            "list",
            "api-key",
        ]
    }

    fn examples(&self) -> Vec<Example<'_>> {
        vec![Example {
            description: "Show stored provider credentials",
            example: "agent provider auth status",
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
            let entries = vault
                .list_providers()
                .map_err(|e| LabeledError::new(format!("Failed to list credentials: {e}")))?;

            let mut rows: Vec<Value> = entries
                .into_iter()
                .map(|entry| {
                    let (cred_type, expiry) = match entry.credential_type {
                        CredentialType::ApiKey => {
                            ("api_key".to_string(), Value::nothing(call.head))
                        }
                        CredentialType::OAuth => {
                            let exp = entry
                                .expires_at
                                .map(|t| Value::int(t as i64, call.head))
                                .unwrap_or(Value::nothing(call.head));
                            ("oauth".to_string(), exp)
                        }
                    };
                    Value::record(
                        nu_protocol::record! {
                            "provider" => Value::string(entry.name, call.head),
                            "type" => Value::string(cred_type, call.head),
                            "expires_at" => expiry,
                        },
                        call.head,
                    )
                })
                .collect();

            // github-copilot stores its tokens in files, not the vault.
            if let Some(record) = read_copilot_token_record(&application_paths.copilot_token_dir)
                .map_err(LabeledError::new)?
            {
                let expiry = record
                    .expires_at
                    .map(|t| Value::int(t, call.head))
                    .unwrap_or(Value::nothing(call.head));
                rows.push(Value::record(
                    nu_protocol::record! {
                        "provider" => Value::string("github-copilot", call.head),
                        "type" => Value::string("oauth", call.head),
                        "expires_at" => expiry,
                    },
                    call.head,
                ));
            }

            Ok(Value::list(rows, call.head))
        })();
        agnt_runtime::logging::LogStore::flush_process_ring();
        result
    }
}
