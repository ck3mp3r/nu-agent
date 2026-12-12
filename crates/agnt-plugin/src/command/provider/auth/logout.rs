use nu_plugin::{EngineInterface, EvaluatedCall, PluginCommand, SimplePluginCommand};
use nu_protocol::{Category, Example, LabeledError, Signature, SyntaxShape, Value};

use agnt_runtime::config::copilot_tokens::read_copilot_token_record;
use agnt_runtime::config::vault::{Vault, VaultProbes};
use agnt_runtime::utils::process_env;

use crate::command::logging::{environment_level, install_logging};
use crate::plugin::AgentPlugin;

pub struct AgentProviderAuthLogout;

impl Default for AgentProviderAuthLogout {
    fn default() -> Self {
        Self
    }
}

impl SimplePluginCommand for AgentProviderAuthLogout {
    type Plugin = AgentPlugin;

    fn name(&self) -> &str {
        "agent provider auth logout"
    }

    fn description(&self) -> &str {
        "Clear stored credentials for an LLM provider"
    }

    fn extra_description(&self) -> &str {
        "Removes the stored credential entry for the specified provider from the \
         nu-agent vault (OS keychain, or the file store when no keychain is available)."
    }

    fn search_terms(&self) -> Vec<&str> {
        vec![
            "auth",
            "logout",
            "provider",
            "credentials",
            "clear",
            "api-key",
        ]
    }

    fn examples(&self) -> Vec<Example<'_>> {
        vec![Example {
            description: "Clear stored credentials for a provider",
            example: "agent provider auth logout openai",
            result: None,
        }]
    }

    fn signature(&self) -> Signature {
        Signature::build(PluginCommand::name(self))
            .required(
                "name",
                SyntaxShape::String,
                "Provider name to clear credentials for",
            )
            .category(Category::Experimental)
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
            let name: String = call.req(0)?;
            let application_paths = agnt_runtime::config::Paths::resolve_from_config_or_default()
                .map_err(|e| {
                LabeledError::new(format!("Failed to resolve application paths: {e}"))
            })?;

            // github-copilot stores its tokens in files, not the vault.
            if (name == "github-copilot" || name == "copilot")
                && read_copilot_token_record(&application_paths.copilot_token_dir)
                    .map_err(LabeledError::new)?
                    .is_some()
            {
                remove_copilot_token_files(&application_paths.copilot_token_dir)
                    .map_err(LabeledError::new)?;
                return Ok(Value::string(
                    format!("Removed credentials for '{name}'"),
                    call.head,
                ));
            }

            let vault = Vault::auto_select(
                &process_env(),
                &application_paths.secrets_path,
                VaultProbes::default(),
            )
            .map_err(|e| LabeledError::new(e.to_string()))?;

            let removed = vault
                .remove_provider(&name)
                .map_err(|e| LabeledError::new(format!("Failed to remove credentials: {e}")))?;

            match removed {
                true => Ok(Value::string(
                    format!("Removed credentials for '{name}'"),
                    call.head,
                )),
                false => Ok(Value::string(
                    format!("No stored credentials for '{name}'"),
                    call.head,
                )),
            }
        })();
        agnt_runtime::logging::LogStore::flush_process_ring();
        result
    }
}

// region:    --- Support

/// Delete the Copilot credential files, leaving the directory in place.
///
/// `copilot.json` is rig 0.45's record; `access-token` and `api-key.json` are
/// the pre-0.45 layout, removed so a logout also clears an upgraded install.
fn remove_copilot_token_files(dir: &std::path::Path) -> Result<(), String> {
    for file in ["copilot.json", "access-token", "api-key.json"] {
        let path = dir.join(file);
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Failed to remove {}: {e}", path.display())),
        }
    }
    Ok(())
}

// endregion: --- Support
