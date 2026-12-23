//! The clap flag structs shared by every runtime mode, and their value parsers.

use std::path::Path;

use agnt_runtime::config::{PluginConfig, TomlConfigError};
use agnt_runtime::conversation::mode_logic::AgentMode;
use agnt_runtime::utils::env_map::EnvMap;
use clap::{ArgAction, Args};

use crate::error::{Error, Result};

// region:    --- Types

/// TUI presentation flags shared by the default mode and the A2A server.
///
/// The ACP server renders no TUI, so it does not accept these flags.
#[derive(Debug, Args)]
pub struct UiArgs {
    #[arg(long, help = crate::dispatch::valid_theme_values())]
    pub theme: Option<String>,

    /// Clipboard backend: `auto` (the default), `native`, or `osc52`.
    #[arg(long, help = crate::dispatch::valid_clipboard_values())]
    pub clipboard: Option<String>,
}

/// Flags shared by every runtime mode.
#[derive(Debug, Args)]
pub struct AgentArgs {
    /// Execution mode: `tui` (full-screen), `tty` (plain-text prompt), or
    /// `headless` (the standing A2A log, `agent a2a` only).
    ///
    /// Omit it to resolve the mode from `AGENT_MODE`, then the `mode` key of
    /// config.toml, then the built-in `tui`.
    #[arg(long, global = true, value_parser = parse_agent_mode)]
    pub mode: Option<AgentMode>,

    /// Model in provider/model format (e.g. 'openai/gpt-4o').
    #[arg(short = 'm', long, global = true)]
    pub model: Option<String>,

    /// API key override for the provider.
    #[arg(long, global = true)]
    pub api_key: Option<String>,

    /// Custom API endpoint URL.
    #[arg(long, global = true)]
    pub base_url: Option<String>,

    /// Directory holding the session's plugins (default: the config directory's
    /// plugins subdirectory).
    #[arg(long, global = true)]
    pub plugin_path: Option<String>,

    /// Sampling temperature (0.0 to 2.0).
    #[arg(long, global = true)]
    pub temperature: Option<f64>,

    /// Maximum context window size (input + output).
    #[arg(long, global = true)]
    pub max_context_tokens: Option<u64>,

    /// Maximum output tokens.
    #[arg(long, global = true)]
    pub max_output_tokens: Option<u64>,

    /// Maximum tool calling turns.
    #[arg(long, global = true)]
    pub max_turns: Option<u32>,

    /// Session ID to use (auto-creates if it does not exist).
    #[arg(long, global = true)]
    pub session: Option<String>,

    /// Timeout for tool execution (e.g. '30sec').
    #[arg(short = 't', long, global = true)]
    pub tool_timeout: Option<String>,

    /// Enable or disable the repetition guard (on/off).
    #[arg(long, global = true)]
    pub repetition_guard: Option<String>,

    /// Session store backend: sqlite or memory.
    #[arg(long, global = true)]
    pub store: Option<String>,

    /// Increase UX detail; repeat for more detail (-v, -vv, -vvv).
    #[arg(short = 'v', long, action = ArgAction::Count, global = true)]
    pub verbose: u8,

    /// Suppress non-essential UX progress output.
    #[arg(short = 'q', long, global = true)]
    pub quiet: bool,

    /// Log line format: `text` (the painted rows) or `json` (one object per line).
    ///
    /// Defaults to `json` in headless mode and `text` in every other mode.
    #[arg(long, global = true, value_parser = parse_log_format)]
    pub log_format: Option<agnt_tty::LogFormat>,

    /// Log level for file-based logging (error|warn|info|debug|trace|off).
    ///
    /// `off` silences the file while the in-memory ring keeps recording, so the
    /// dump a quit or a panic appends still carries the run's warnings.
    #[arg(long, global = true)]
    pub log_level: Option<String>,

    /// Agent persona name (loads .agents/<name>.md).
    #[arg(long, global = true)]
    pub agent: Option<String>,

    /// Agent instance identity for multi-agent messaging.
    #[arg(long, global = true)]
    pub name: Option<String>,
}

// endregion: --- Types

// region:    --- AgentArgs: Impls

impl AgentArgs {
    /// The execution mode this run dispatches on.
    ///
    /// Resolution order, highest first: `--mode`, `AGENT_MODE`, the `mode` key
    /// of `config_path`, and the built-in `tui`. The key is read on its own,
    /// without the run's full config load: the mode selects the surface before
    /// any startup runs.
    pub(crate) fn resolve_mode(&self, env: &EnvMap, config_path: &Path) -> Result<AgentMode> {
        if let Some(mode) = self.mode {
            return Ok(mode);
        }
        if let Some(mode) = mode_from_env(env)? {
            return Ok(mode);
        }
        let configured = PluginConfig::load_mode(config_path).map_err(config_read_error)?;
        Ok(configured.unwrap_or(AgentMode::Tui))
    }
}

// endregion: --- AgentArgs: Impls

// region:    --- Support

/// The environment variable that names the execution mode.
const ENV_MODE: &str = "AGENT_MODE";

/// Map a config-file read failure onto the run's error.
///
/// The message is the one the run's own config load reports: this read runs
/// first, and a file that cannot be parsed must fail the same way whichever
/// read reaches it first.
fn config_read_error(err: TomlConfigError) -> Error {
    let message = match err {
        TomlConfigError::Parse(err) => format!("Failed to load config.toml: {err}"),
        other => other.to_string(),
    };
    Error::Custom(message)
}

/// The mode `AGENT_MODE` names, or `None` when the variable is unset or empty.
///
/// A value no mode answers to is a hard error naming the variable and the legal
/// values: a run that asked for a surface the build does not carry never starts
/// under another one.
fn mode_from_env(env: &EnvMap) -> Result<Option<AgentMode>> {
    let Some(raw) = env.get(ENV_MODE).filter(|raw| !raw.is_empty()) else {
        return Ok(None);
    };
    parse_agent_mode(raw)
        .map(Some)
        .map_err(|err| Error::Custom(format!("{ENV_MODE}: {err}")))
}

// endregion: --- Support

// region:    --- Value parsers

/// Parse the `--mode` value into the runtime's mode.
///
/// The flag's text, the environment's text and the config key's text are read
/// through [`AgentMode::from_name`], so no two of them can name different
/// values. Every consumer holds the parsed mode: no mode decision parses a
/// string.
fn parse_agent_mode(value: &str) -> core::result::Result<AgentMode, String> {
    AgentMode::from_name(value).ok_or_else(|| AgentMode::unknown_name(value))
}

/// Parse the `--log-format` value into the surface's line shape.
///
/// The flag's text is read here once and nowhere else: every consumer holds the
/// parsed format, so no format decision parses a string.
fn parse_log_format(value: &str) -> core::result::Result<agnt_tty::LogFormat, String> {
    agnt_tty::LogFormat::from_name(value)
        .ok_or_else(|| format!("unknown log format '{value}'; expected one of: text, json"))
}

// endregion: --- Value parsers
