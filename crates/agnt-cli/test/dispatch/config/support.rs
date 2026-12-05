use super::*;

use clap::Parser;

use crate::Cli;

pub(super) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Test Support

pub(super) fn parse_args(argv: &[&str]) -> Result<AgentArgs> {
    let mut full = vec!["agent"];
    full.extend_from_slice(argv);
    let cli = Cli::try_parse_from(full)?;
    Ok(cli.args)
}

/// Keep the config load from probing the OS keychain.
///
/// nextest runs each test in its own process, so mutating the process
/// environment here cannot race with another test.
pub(super) fn force_env_only_vault() {
    // SAFETY: nextest gives each test its own process, so no other thread
    // reads the environment concurrently.
    unsafe { std::env::set_var("AGENT_VAULT_BACKEND", "env") }
}

/// Write `contents` to `<dir>/nu-agent/config.toml` and return the path.
pub(super) fn write_config(dir: &tempfile::TempDir, contents: &str) -> Result<std::path::PathBuf> {
    let config_dir = dir.path().join("nu-agent");
    std::fs::create_dir_all(&config_dir)
        .map_err(|e| format!("failed to create config dir: {e}"))?;
    let path = config_dir.join("config.toml");
    std::fs::write(&path, contents).map_err(|e| format!("failed to write config: {e}"))?;
    Ok(path)
}

// endregion: --- Test Support
