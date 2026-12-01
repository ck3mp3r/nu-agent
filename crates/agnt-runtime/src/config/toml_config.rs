use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::utils::env_map::{EnvMap, process_env};

use super::PluginConfig;
use super::cmd_refs::{CMD_PREFIX, CmdRunner, DEFAULT_TIMEOUT, ProcessCmdRunner, resolve_cmd_refs};
use super::paths::{Paths, PathsError};

#[derive(Debug)]
pub enum TomlConfigError {
    InvalidApiKey(String),
    CmdHelper(String),
    Paths(String),
    NotFound(PathBuf),
    Parse(toml::de::Error),
    Io(std::io::Error),
}

impl std::fmt::Display for TomlConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidApiKey(message) => write!(f, "{message}"),
            Self::CmdHelper(message) => write!(f, "{message}"),
            Self::Paths(message) => write!(f, "{message}"),
            Self::NotFound(p) => write!(f, "config not found at {}", p.display()),
            Self::Parse(e) => write!(f, "failed to parse config.toml: {e}"),
            Self::Io(e) => write!(f, "IO error reading config.toml: {e}"),
        }
    }
}

impl std::error::Error for TomlConfigError {}

/// Map a path-resolution failure onto the config error.
fn paths_error(error: PathsError) -> TomlConfigError {
    TomlConfigError::Paths(format!("failed to resolve the config path: {error}"))
}

/// Load PluginConfig from config.toml.
/// Returns `PluginConfig::default()` if the file doesn't exist (not an error).
/// Returns an error only if the file exists but can't be read or parsed.
pub fn load() -> Result<PluginConfig, TomlConfigError> {
    let path = Paths::bootstrap_config_path().map_err(paths_error)?;
    load_from(&path)
}

/// Load PluginConfig from an explicit path.
///
/// Resolves the `cmd:` helper timeout with `AGENT_CMD_TIMEOUT_SECS` >
/// `cmd_timeout_secs` > [`DEFAULT_TIMEOUT`] precedence.
///
/// Returns `PluginConfig::default()` if the file doesn't exist (not an error).
/// Returns an error only if the file exists but can't be read or parsed.
pub fn load_from(path: &Path) -> Result<PluginConfig, TomlConfigError> {
    let timeout = resolve_cmd_timeout(path)?;
    load_from_with(path, &ProcessCmdRunner::new(timeout))
}

/// Load PluginConfig from an explicit path, resolving `cmd:` references with `runner`.
///
/// Returns `PluginConfig::default()` if the file doesn't exist (not an error).
/// Returns an error only if the file exists but can't be read, parsed, or
/// resolved.
pub fn load_from_with(
    path: &Path,
    runner: &(impl CmdRunner + ?Sized),
) -> Result<PluginConfig, TomlConfigError> {
    if !path.exists() {
        return Ok(PluginConfig::default());
    }
    let contents = std::fs::read_to_string(path).map_err(TomlConfigError::Io)?;
    let mut value: toml::Value = toml::from_str(&contents).map_err(TomlConfigError::Parse)?;
    let config: PluginConfig = toml::from_str(&contents).map_err(TomlConfigError::Parse)?;
    validate_api_keys(&config)?;
    validate_paths(&config)?;
    resolve_cmd_refs(&mut value, runner).map_err(|e| TomlConfigError::CmdHelper(e.to_string()))?;
    value.try_into().map_err(TomlConfigError::Parse)
}

/// Resolve the `cmd:` helper timeout: env > config.toml > default.
fn resolve_cmd_timeout(path: &Path) -> Result<Duration, TomlConfigError> {
    resolve_cmd_timeout_with(path, &process_env())
}

/// Resolve the `cmd:` helper timeout from an explicit environment map.
///
/// The map-taking variant keeps the precedence testable without mutating the
/// process environment.
fn resolve_cmd_timeout_with(path: &Path, env: &EnvMap) -> Result<Duration, TomlConfigError> {
    if let Some(secs) = env
        .get("AGENT_CMD_TIMEOUT_SECS")
        .and_then(|raw| raw.parse::<u64>().ok())
    {
        return Ok(Duration::from_secs(secs));
    }
    if !path.exists() {
        return Ok(DEFAULT_TIMEOUT);
    }
    let contents = std::fs::read_to_string(path).map_err(TomlConfigError::Io)?;
    let value: toml::Value = toml::from_str(&contents).map_err(TomlConfigError::Parse)?;
    let secs = value
        .get("cmd_timeout_secs")
        .and_then(toml::Value::as_integer)
        .and_then(|secs| u64::try_from(secs).ok());
    Ok(secs.map_or(DEFAULT_TIMEOUT, Duration::from_secs))
}

/// Reject raw API key literals in config.toml.
///
/// Every `providers.<name>.api_key` value must be a `store:`, `env:`, or
/// `cmd:` reference. A raw literal would put a plaintext secret on disk, so it
/// is a hard error.
fn validate_api_keys(config: &PluginConfig) -> Result<(), TomlConfigError> {
    for (name, provider) in &config.providers {
        let Some(api_key) = &provider.api_key else {
            continue;
        };
        if api_key.starts_with("store:")
            || api_key.starts_with("env:")
            || api_key.starts_with(CMD_PREFIX)
        {
            continue;
        }
        return Err(TomlConfigError::InvalidApiKey(format!(
            "api_key in [providers.{name}] must be a store:, env:, or cmd: reference, not a raw value. Use: agent provider auth login {name}"
        )));
    }
    Ok(())
}

/// Validate the `[paths]` block before any consumer resolves a path.
///
/// Every `[paths]` base override must be absolute or start with `~`: an
/// override re-roots its whole tree, so a relative value cannot name a base
/// that stands on its own.
fn validate_paths(config: &PluginConfig) -> Result<(), TomlConfigError> {
    let Some(paths) = config.paths.as_ref() else {
        return Ok(());
    };
    let fields = [
        ("[paths].data_home", paths.data_home.as_deref()),
        ("[paths].cache_home", paths.cache_home.as_deref()),
        ("[paths].state_home", paths.state_home.as_deref()),
    ];
    for (field, value) in fields {
        let Some(value) = value.filter(|value| !value.is_empty()) else {
            continue;
        };
        if Path::new(value).is_absolute() || value == "~" || value.starts_with("~/") {
            continue;
        }
        return Err(TomlConfigError::Paths(format!(
            "{field} must be an absolute path or start with '~', not the relative path '{value}'"
        )));
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../test/config/cmd_timeout.rs"]
mod cmd_timeout_test;
