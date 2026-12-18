//! `agent provider` subcommand dispatch.

use agnt_runtime::config::copilot_tokens::{
    read_copilot_token_record, verify_copilot_login_persistence,
};
use agnt_runtime::config::vault::{CredentialType, Vault, VaultProbes};
use agnt_runtime::utils::process_env;

use crate::ProviderAuthCommand;
use crate::ProviderCommand;
use crate::ProviderLoginArgs;
use crate::ProviderLogoutArgs;
use crate::error::{Error, Result};

use super::table::print_table;

// region:    --- ProviderCommand: Impls

impl ProviderCommand {
    /// Dispatch an `agent provider` subcommand.
    pub(crate) async fn run(&self) -> Result<()> {
        match self {
            Self::Auth(auth) => auth.run().await,
        }
    }
}

impl ProviderAuthCommand {
    /// Dispatch an `agent provider auth` subcommand.
    async fn run(&self) -> Result<()> {
        match self {
            Self::Login(args) => run_provider_login(args).await,
            Self::Logout(args) => run_provider_logout(args),
            Self::Status => run_provider_status(),
        }
    }
}

// endregion: --- ProviderCommand: Impls

// region:    --- Functions

/// Authenticate with an LLM provider.
async fn run_provider_login(args: &ProviderLoginArgs) -> Result<()> {
    let name = args.name.as_str();

    // github-copilot uses the OAuth device-code flow.
    if is_copilot(name) {
        return run_copilot_login().await;
    }

    let key = match &args.api_key {
        Some(key) => key.clone(),
        None => read_stdin_key().ok_or_else(|| {
            Error::Custom(
                "API key required. Use --api-key <key> or pipe the key: echo \"sk-...\" | agent provider auth login <name>"
                    .to_string(),
            )
        })?,
    };

    let application_paths = agnt_runtime::config::Paths::resolve_from_config_or_default()
        .map_err(|e| Error::Custom(format!("Failed to resolve application paths: {e}")))?;
    let vault = Vault::auto_select(
        &process_env(),
        &application_paths.secrets_path,
        VaultProbes::default(),
    )
    .map_err(|e| Error::Custom(e.to_string()))?;
    vault
        .store_api_key(name, &key)
        .map_err(|e| Error::Custom(format!("Failed to store API key: {e}")))?;

    println!("Stored API key for '{name}'");
    Ok(())
}

/// Run the GitHub Copilot OAuth device-code flow.
async fn run_copilot_login() -> Result<()> {
    use agnt_runtime::conversation::providers::copilot_device_login;
    use agnt_runtime::types::DeviceCodeHandler;

    let handler = DeviceCodeHandler::new(|prompt| {
        eprintln!(
            "Sign in with GitHub Copilot:\n  1) Visit: {}\n  2) Enter code: {}",
            prompt.verification_uri, prompt.user_code
        );
    });

    let paths = agnt_runtime::config::Paths::resolve_from_config_or_default()
        .map_err(|e| Error::Custom(format!("Failed to resolve application paths: {e}")))?;
    let token_dir = copilot_device_login(handler, paths.copilot_token_dir)
        .await
        .map_err(|e| Error::Custom(e.to_string()))?;
    verify_copilot_login_persistence(&token_dir).map_err(Error::Custom)?;

    println!(
        "Successfully authenticated with GitHub Copilot\n  credentials: {}",
        token_dir.display()
    );
    Ok(())
}

/// Clear stored credentials for an LLM provider.
fn run_provider_logout(args: &ProviderLogoutArgs) -> Result<()> {
    let name = args.name.as_str();
    let application_paths = agnt_runtime::config::Paths::resolve_from_config_or_default()
        .map_err(|e| Error::Custom(format!("Failed to resolve application paths: {e}")))?;

    // github-copilot stores its tokens in files, not the vault.
    if is_copilot(name)
        && read_copilot_token_record(&application_paths.copilot_token_dir)
            .map_err(Error::Custom)?
            .is_some()
    {
        remove_copilot_token_files(&application_paths.copilot_token_dir).map_err(Error::Custom)?;
        println!("Removed credentials for '{name}'");
        return Ok(());
    }

    let vault = Vault::auto_select(
        &process_env(),
        &application_paths.secrets_path,
        VaultProbes::default(),
    )
    .map_err(|e| Error::Custom(e.to_string()))?;
    let removed = vault
        .remove_provider(name)
        .map_err(|e| Error::Custom(format!("Failed to remove credentials: {e}")))?;

    if removed {
        println!("Removed credentials for '{name}'");
    } else {
        println!("No stored credentials for '{name}'");
    }
    Ok(())
}

/// Show stored credentials for all LLM providers.
fn run_provider_status() -> Result<()> {
    let application_paths = agnt_runtime::config::Paths::resolve_from_config_or_default()
        .map_err(|e| Error::Custom(format!("Failed to resolve application paths: {e}")))?;
    let vault = Vault::auto_select(
        &process_env(),
        &application_paths.secrets_path,
        VaultProbes::default(),
    )
    .map_err(|e| Error::Custom(e.to_string()))?;
    let entries = vault
        .list_providers()
        .map_err(|e| Error::Custom(format!("Failed to list credentials: {e}")))?;

    let mut rows: Vec<Vec<String>> = entries
        .iter()
        .map(|entry| {
            let (cred_type, expiry) = match entry.credential_type {
                CredentialType::ApiKey => ("api_key".to_string(), "-".to_string()),
                CredentialType::OAuth => ("oauth".to_string(), format_expiry(entry.expires_at)),
            };
            vec![entry.name.clone(), cred_type, expiry]
        })
        .collect();

    // github-copilot stores its tokens in files, not the vault.
    if let Some(record) =
        read_copilot_token_record(&application_paths.copilot_token_dir).map_err(Error::Custom)?
    {
        rows.push(vec![
            "github-copilot".to_string(),
            "oauth".to_string(),
            format_expiry(record.expires_at.map(|t| t as u64)),
        ]);
    }

    if rows.is_empty() {
        println!("No stored provider credentials.");
        return Ok(());
    }

    print_table(&["PROVIDER", "TYPE", "EXPIRES AT"], &rows);
    Ok(())
}

// endregion: --- Functions

// region:    --- Support

/// Whether `provider` names the GitHub Copilot provider.
///
/// A provider name is an external identity string, so this predicate is the one
/// place in the CLI where a name decides behavior: Copilot keeps its credentials
/// in rig's token files rather than in the vault. The runtime's own provider
/// lookup (`agnt-runtime` `config/env.rs`) and the plugin's auth commands carry
/// the same comparison; a shared identity type is the cross-crate fix, and this
/// is the CLI's single site until it lands.
fn is_copilot(provider: &str) -> bool {
    provider == "github-copilot" || provider == "copilot"
}

/// Read a non-empty API key from piped stdin, or `None` when stdin is a terminal.
fn read_stdin_key() -> Option<String> {
    use std::io::{IsTerminal, Read};

    if std::io::stdin().is_terminal() {
        return None;
    }
    let mut buffer = String::new();
    std::io::stdin().read_to_string(&mut buffer).ok()?;
    let trimmed = buffer.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Format a unix-seconds expiry as RFC 3339, or `-` when absent.
fn format_expiry(expires_at: Option<u64>) -> String {
    let Some(seconds) = expires_at else {
        return "-".to_string();
    };
    chrono::DateTime::<chrono::Utc>::from_timestamp(seconds as i64, 0)
        .map(|dt| dt.to_rfc3339())
        .unwrap_or_else(|| seconds.to_string())
}

/// Delete the Copilot credential files, leaving the directory in place.
///
/// `copilot.json` is rig 0.45's record; `access-token` and `api-key.json` are
/// the pre-0.45 layout, removed so a logout also clears an upgraded install.
fn remove_copilot_token_files(dir: &std::path::Path) -> core::result::Result<(), String> {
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

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/dispatch/utility/provider.rs"]
mod provider_test;

// endregion: --- Tests
