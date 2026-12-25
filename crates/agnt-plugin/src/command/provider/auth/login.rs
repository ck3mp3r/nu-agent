use nu_plugin::{EngineInterface, EvaluatedCall, PluginCommand, SimplePluginCommand};
use nu_protocol::{Category, Example, LabeledError, Signature, SyntaxShape, Value};

use agnt_runtime::config::vault::{Vault, VaultProbes};
use agnt_runtime::utils::process_env;

use crate::command::logging::{environment_level, install_logging};
use crate::plugin::AgentPlugin;

pub struct AgentProviderAuthLogin;

impl Default for AgentProviderAuthLogin {
    fn default() -> Self {
        Self
    }
}

impl SimplePluginCommand for AgentProviderAuthLogin {
    type Plugin = AgentPlugin;

    fn name(&self) -> &str {
        "agent provider auth login"
    }

    fn description(&self) -> &str {
        "Authenticate with an LLM provider"
    }

    fn extra_description(&self) -> &str {
        "Stores credentials in the OS keychain. For github-copilot, runs the OAuth \
         device-code flow. For other providers, accepts an API key via --api-key or piped \
         from stdin. Falls back to a file store when no keychain is available."
    }

    fn search_terms(&self) -> Vec<&str> {
        vec!["auth", "login", "provider", "api-key", "copilot", "oauth"]
    }

    fn examples(&self) -> Vec<Example<'_>> {
        vec![
            Example {
                description: "Authenticate with a provider using an API key",
                example: "agent provider auth login openai --api-key sk-...",
                result: None,
            },
            Example {
                description: "Authenticate with GitHub Copilot via device-code flow",
                example: "agent provider auth login github-copilot",
                result: None,
            },
            Example {
                description: "Authenticate with a provider by piping the API key",
                example: "echo \"sk-...\" | agent provider auth login openai",
                result: None,
            },
        ]
    }

    fn signature(&self) -> Signature {
        Signature::build(PluginCommand::name(self))
            .required(
                "name",
                SyntaxShape::String,
                "Provider name (e.g. 'openai', 'anthropic', 'github-copilot')",
            )
            .named(
                "api-key",
                SyntaxShape::String,
                "API key to store (alternatively, pipe via stdin: echo \"sk-...\" | agent provider auth login <name>)",
                None,
            )
            .category(Category::Experimental)
    }

    fn run(
        &self,
        plugin: &AgentPlugin,
        _engine: &EngineInterface,
        call: &EvaluatedCall,
        input: &Value,
    ) -> Result<Value, LabeledError> {
        install_logging(None, environment_level(), call.head)?;
        let result = (|| -> Result<Value, LabeledError> {
            let name: String = call.req(0)?;

            // github-copilot uses the OAuth device-code flow.
            if name == "github-copilot" || name == "copilot" {
                crate::block_on!(plugin, async {
                    use agnt_runtime::config::copilot_tokens::verify_copilot_login_persistence;
                    use agnt_runtime::conversation::providers::copilot_device_login;
                    use agnt_runtime::types::DeviceCodeHandler;

                    let handler = DeviceCodeHandler::new(|prompt| {
                        eprintln!(
                            "Sign in with GitHub Copilot:\n  1) Visit: {}\n  2) Enter code: {}",
                            prompt.verification_uri, prompt.user_code
                        );
                    });

                    let paths = agnt_runtime::config::Paths::resolve_from_config_or_default()
                        .map_err(|e| {
                            LabeledError::new(format!("Failed to resolve application paths: {e}"))
                        })?;
                    let token_dir = copilot_device_login(handler, paths.copilot_token_dir)
                        .await
                        .map_err(|error| crate::error::plugin_error(error, call.head))?;
                    verify_copilot_login_persistence(&token_dir).map_err(LabeledError::new)?;

                    Ok(Value::string(
                        format!(
                            "Successfully authenticated with GitHub Copilot\n  credentials: {}",
                            token_dir.display()
                        ),
                        call.head,
                    ))
                })
            } else {
                // API key from --api-key flag, or piped via stdin
                let key = if let Some(k) = call
                    .get_flag::<String>("api-key")
                    .map_err(|e| LabeledError::new(format!("Failed to get --api-key flag: {e}")))?
                {
                    k
                } else if let Ok(k) = input.as_str() {
                    k.to_string()
                } else {
                    return Err(LabeledError::new("API key required").with_label(
                        "Use --api-key <key> or pipe the key: echo \"sk-...\" | agent provider auth login <name>",
                        call.head,
                    ));
                };

                let application_paths =
                    agnt_runtime::config::Paths::resolve_from_config_or_default().map_err(|e| {
                        LabeledError::new(format!("Failed to resolve application paths: {e}"))
                    })?;
                let vault = Vault::auto_select(
                    &process_env(),
                    &application_paths.secrets_path,
                    VaultProbes::default(),
                )
                .map_err(|e| LabeledError::new(e.to_string()))?;
                vault
                    .store_api_key(&name, &key)
                    .map_err(|e| LabeledError::new(format!("Failed to store API key: {e}")))?;

                Ok(Value::string(
                    format!("Stored API key for '{name}'"),
                    call.head,
                ))
            }
        })();
        agnt_runtime::logging::LogStore::flush_process_ring();
        result
    }
}
