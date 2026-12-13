//! The clap flag structs shared by every runtime mode, and their value parsers.

use agnt_runtime::conversation::mode_logic::AgentMode;
use clap::{ArgAction, Args};

// region:    --- Types

/// TUI presentation flags shared by the default mode and the A2A server.
///
/// The ACP server renders no TUI, so it does not accept these flags.
#[derive(Debug, Args)]
pub struct UiArgs {
    #[arg(long, help = crate::dispatch::valid_theme_values())]
    pub theme: Option<String>,
}

/// Flags shared by every runtime mode.
#[derive(Debug, Args)]
pub struct AgentArgs {
    /// Execution mode: `tui` (full-screen), `tty` (plain-text prompt), or
    /// `headless` (the standing A2A log, `agent a2a` only).
    #[arg(long, global = true, default_value = "tui", value_parser = parse_agent_mode)]
    pub mode: AgentMode,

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

// region:    --- Value parsers

/// Parse the `--mode` value into the runtime's mode.
///
/// The flag's text is read here once and nowhere else: every consumer holds the
/// parsed mode, so no mode decision parses a string. `tui` is the default, so a
/// run without the flag selects the TUI whatever the terminal state.
fn parse_agent_mode(value: &str) -> core::result::Result<AgentMode, String> {
    match value {
        "tui" => Ok(AgentMode::Tui),
        "tty" => Ok(AgentMode::Tty),
        "headless" => Ok(AgentMode::Headless),
        other => Err(format!(
            "unknown mode '{other}'; expected one of: tui, tty, headless"
        )),
    }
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
