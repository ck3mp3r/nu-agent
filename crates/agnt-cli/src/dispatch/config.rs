//! clap-based config, UI policy, theme, and compaction resolution for the CLI.

use std::path::Path;
use std::time::Duration;

use agnt_render::ThemeName;
use agnt_runtime::config::StoreType;
use agnt_runtime::config::{self, Config, PluginConfig};
use agnt_runtime::conversation::mode_logic::AgentMode;
use agnt_runtime::utils::process_env;
use agnt_tty::policy::{ContentTier, UiPolicy, Verbosity};
use agnt_tty::{LogFormat, LogSurface};

use crate::AgentArgs;
use crate::error::{Error, Result};

// region:    --- Config

/// Resolve the runtime config and plugin config from config.toml and clap flags.
///
/// `config_path` is the config file the entry point discovered from the resolved
/// [`Paths`](agnt_runtime::config::Paths); this function never re-derives it.
///
/// `a2a_session` marks the session the a2a subcommand starts: it always runs the
/// A2A server, so its plugin config is marked a2a-capable even when config.toml
/// stays silent. Other entry points pass `false` and keep config.toml's value.
///
/// Resolution pipeline:
/// 1. Load `PluginConfig` from config.toml and resolve the active model role.
///    `--model` selects the role; otherwise `models.default` is used.
/// 2. Apply clap flag overrides (temperature, max-context/output-tokens, etc.).
/// 3. Mark the plugin config a2a-capable for an a2a session.
/// 4. Validate and return.
pub fn resolve_config_from_clap(
    args: &AgentArgs,
    config_path: &Path,
    a2a_session: bool,
) -> Result<(Config, PluginConfig)> {
    let (mut config, mut plugin_config) =
        config::resolve_startup_config(config_path, args.model.as_deref())
            .map_err(map_config_load_error)?;

    apply_cli_flags_from_clap(&mut config, args);

    if a2a_session {
        plugin_config.a2a_enabled = Some(true);
    }

    config
        .validate()
        .map_err(|msg| Error::Custom(format!("Config validation failed: {msg}")))?;

    Ok((config, plugin_config))
}

/// Map a shared config-load error to a CLI error.
fn map_config_load_error(err: config::ConfigLoadError) -> Error {
    use config::ConfigLoadError;
    let message = match err {
        ConfigLoadError::NotFound(_) => "No configuration found. Run `agent config init` to generate a starter config.toml, or create one manually at ~/.config/nu-agent/config.toml".to_string(),
        ConfigLoadError::Toml(e) => format!("Failed to load config.toml: {e}"),
        ConfigLoadError::UnknownRole(role) => format!(
            "Unknown model role: '{role}'. Available roles: see models in config.toml"
        ),
        ConfigLoadError::NoDefaultModel => "No model configured. Edit config.toml to add a model:\n  [models.default]\n  model = \"ollama-cloud/glm-5.2\"\n\nRun `agent models sync && agent models list` to see available models.".to_string(),
        ConfigLoadError::Resolve(msg) => format!("Failed to resolve model: {msg}"),
        ConfigLoadError::Vault(e) => e.to_string(),
        ConfigLoadError::Paths(e) => format!("Failed to resolve application paths: {e}"),
    };
    Error::Custom(message)
}

/// Apply clap flag overrides to a Config (highest precedence).
pub fn apply_cli_flags_from_clap(config: &mut Config, args: &AgentArgs) {
    if let Some(api_key) = &args.api_key {
        config.api_key = Some(api_key.clone());
    }
    if let Some(base_url) = &args.base_url {
        config.base_url = Some(base_url.clone());
    }
    if let Some(plugin_path) = &args.plugin_path {
        config.plugin_path = Some(plugin_path.clone());
    }
    if let Some(temperature) = args.temperature {
        config.temperature = Some(temperature);
    }
    if let Some(max_context) = args.max_context_tokens.and_then(|v| u32::try_from(v).ok()) {
        config.max_context_tokens = Some(max_context);
    }
    if let Some(max_output) = args.max_output_tokens.and_then(|v| u32::try_from(v).ok()) {
        config.max_output_tokens = Some(max_output);
    }
    if let Some(max_turns) = args.max_turns {
        config.max_tool_turns = Some(max_turns);
    }

    // --repetition-guard: enable/disable repetition guard ("on"/"off").
    if let Some(val) = &args.repetition_guard {
        config.repetition_guard = match val.as_str() {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        };
    }
}

// endregion: --- Config

// region:    --- UI policy

/// Resolve the UI policy from clap `--quiet` / `--verbose` flags and the mode.
pub fn resolve_ui_policy_from_clap(args: &AgentArgs, mode: AgentMode) -> UiPolicy {
    let quiet = args.quiet;
    let verbosity = if quiet {
        Verbosity::Quiet
    } else {
        match args.verbose {
            0 => Verbosity::Normal,
            1 => Verbosity::Verbose,
            2 => Verbosity::VeryVerbose,
            _ => Verbosity::Trace,
        }
    };
    UiPolicy {
        quiet,
        verbosity,
        tier: content_tier(mode, verbosity),
    }
}

/// The content tier this mode draws at `verbosity`.
///
/// The interactive surfaces sit at the last rung at every verbosity: their rows
/// are a transcript a reader scrolls, so nothing is withheld from them. The
/// headless log climbs one rung per `-v` — its default is the signal set alone,
/// `-v 1` adds the call summaries and the turn's token total, and `-v 2` adds the
/// bodies.
fn content_tier(mode: AgentMode, verbosity: Verbosity) -> ContentTier {
    match mode {
        AgentMode::Tui | AgentMode::Tty => ContentTier::Bodies,
        AgentMode::Headless => match verbosity {
            Verbosity::Quiet | Verbosity::Normal => ContentTier::Signals,
            Verbosity::Verbose => ContentTier::Calls,
            Verbosity::VeryVerbose | Verbosity::Trace => ContentTier::Bodies,
        },
    }
}

// endregion: --- UI policy

// region:    --- Log surface

/// Resolve the log surface from the clap `--log-format` flag and the mode.
///
/// The flag's default is the mode's own: the headless standing log is read by a
/// collector, so it writes JSON; every other mode paints rows a human reads. An
/// explicit flag wins in both directions — a headless run can ask for the text
/// rows, and a TTY run can ask for JSON to pipe.
///
/// `is_tty` is stderr's own answer, read at the surface's own boundary: the
/// surface paints colour and a spinner only where a terminal takes them.
pub(crate) fn resolve_log_surface_from_clap(
    args: &AgentArgs,
    mode: AgentMode,
    is_tty: bool,
) -> LogSurface {
    let format = args.log_format.unwrap_or(if mode == AgentMode::Headless {
        LogFormat::Json
    } else {
        LogFormat::Text
    });
    if mode == AgentMode::Headless {
        LogSurface::standing(is_tty, format)
    } else {
        LogSurface::single_turn(is_tty, format)
    }
}

// endregion: --- Log surface

// region:    --- Theme

/// Every valid `--theme` value, in picker order, joined with `, `.
pub(crate) fn valid_theme_values() -> String {
    ThemeName::all()
        .iter()
        .map(|name| name.kebab_name())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Resolve the effective TUI theme name with precedence:
/// 1. `--theme` CLI flag (validated; unknown value = error)
/// 2. `theme` in config.toml (unknown value = ignored with a log warning)
/// 3. Saved preference file (written by the picker)
/// 4. Default: CatppuccinMocha
pub fn resolve_theme_from_clap(
    theme: Option<&str>,
    plugin_config: &PluginConfig,
    theme_path: &Path,
) -> Result<ThemeName> {
    if let Some(flag) = theme {
        return ThemeName::from_name(flag).ok_or_else(|| {
            Error::Custom(format!(
                "Unknown theme: '{flag}'. Valid values: {}",
                valid_theme_values()
            ))
        });
    }

    if let Some(raw) = plugin_config.theme.as_deref() {
        if let Some(name) = ThemeName::from_name(raw) {
            return Ok(name);
        }
        log::warn!("Unknown theme in config.toml: '{raw}'; using default");
    }

    if let Ok(pref) = agnt_runtime::theme_pref::ThemePreference::load_from(theme_path)
        && let Some(raw) = pref.theme.as_deref()
        && let Some(name) = ThemeName::from_name(raw)
    {
        return Ok(name);
    }

    Ok(ThemeName::default())
}

// endregion: --- Theme

// region:    --- Highlight languages

/// Install the configured highlight-language set.
///
/// The renderer keeps one process-wide syntax set and the first install wins,
/// so a second entry point in the same process keeps the set already installed.
pub(crate) fn init_highlight_languages(plugin_config: &PluginConfig) {
    agnt_render::transcript::syntax_packdump::init(
        agnt_render::transcript::syntax_packdump::SyntaxSetSpec::from_config(
            plugin_config.highlight_languages.as_deref(),
        ),
    );
}

// endregion: --- Highlight languages

// region:    --- Session store

/// Resolve the session store type from the clap `--store` flag, then the
/// resolved config value, then the `StoreType` default.
pub fn resolve_store_type_from_clap(
    args: &AgentArgs,
    config_value: Option<StoreType>,
) -> Result<StoreType> {
    match args.store.as_deref() {
        Some(s) => s
            .parse()
            .map_err(|e: String| Error::Custom(format!("Invalid --store value: {e}"))),
        None => Ok(config_value.unwrap_or_default()),
    }
}

/// Resolve the session store type from `AGENT_SESSION_STORE_TYPE`, then the
/// `[session_store]` config block.
///
/// Unlike [`resolve_config_from_clap`], this needs no model role, so commands
/// that only touch the session store work without a full config.
pub fn resolve_session_store_type_from_config() -> Option<StoreType> {
    if let Some(store_type) = config::env::session_store_type_from_env(&process_env()) {
        return Some(store_type);
    }
    session_store_type_from_config_load(PluginConfig::load_bootstrap())
}

/// Resolve the session store type from a config load result.
///
/// A load failure warns and falls back to the default store. A missing
/// config.toml loads as `PluginConfig::default()`, so absence stays silent.
fn session_store_type_from_config_load(
    loaded: std::result::Result<PluginConfig, config::toml_config::TomlConfigError>,
) -> Option<StoreType> {
    match loaded {
        Ok(plugin_config) => plugin_config.session_store.map(|s| s.store_type),
        Err(err) => {
            log::warn!(
                "Failed to load config.toml for the session store type, using the default: {err}"
            );
            None
        }
    }
}

// endregion: --- Session store

// region:    --- Tool timeout

/// Extract the tool execution timeout from the clap `--tool-timeout` flag.
pub fn extract_tool_timeout_from_clap(args: &AgentArgs) -> Result<Duration> {
    match args.tool_timeout.as_deref() {
        Some(s) => parse_duration(s).map_err(Error::Custom),
        None => Ok(Duration::from_secs(30)),
    }
}

/// Parse a Nushell-style duration string (e.g. `30sec`, `500ms`, `2min`).
fn parse_duration(input: &str) -> std::result::Result<Duration, String> {
    let trimmed = input.trim();
    let split = trimmed
        .find(|c: char| c.is_alphabetic() || c == 'µ')
        .unwrap_or(trimmed.len());
    let (num_str, unit) = trimmed.split_at(split);
    let value: f64 = num_str
        .trim()
        .parse()
        .map_err(|_| format!("invalid duration '{input}'"))?;
    let unit = unit.trim().to_lowercase();
    let seconds = match unit.as_str() {
        "" | "s" | "sec" | "secs" | "second" | "seconds" => value,
        "ms" | "milli" | "millis" | "millisecond" | "milliseconds" => value / 1_000.0,
        "us" | "µs" | "micro" | "micros" | "microsecond" | "microseconds" => value / 1_000_000.0,
        "ns" | "nano" | "nanos" | "nanosecond" | "nanoseconds" => value / 1_000_000_000.0,
        "m" | "min" | "mins" | "minute" | "minutes" => value * 60.0,
        "h" | "hr" | "hrs" | "hour" | "hours" => value * 3_600.0,
        "d" | "day" | "days" => value * 86_400.0,
        "w" | "wk" | "week" | "weeks" => value * 604_800.0,
        _ => return Err(format!("unknown duration unit '{unit}' in '{input}'")),
    };
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(format!("invalid duration '{input}'"));
    }
    Ok(Duration::from_secs_f64(seconds))
}

// endregion: --- Tool timeout

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/dispatch/config/cli_flags.rs"]
mod config_cli_flags_test;

#[cfg(test)]
#[path = "../../test/dispatch/config/config_errors.rs"]
mod config_errors_test;

#[cfg(test)]
#[path = "../../test/dispatch/config/log_surface.rs"]
mod config_log_surface_test;

#[cfg(test)]
#[path = "../../test/dispatch/config/resolve.rs"]
mod config_resolve_test;

#[cfg(test)]
#[path = "../../test/dispatch/config/store_type.rs"]
mod config_store_type_test;

#[cfg(test)]
#[path = "../../test/dispatch/config/support.rs"]
mod config_support_test;

#[cfg(test)]
#[path = "../../test/dispatch/config/theme.rs"]
mod config_theme_test;

#[cfg(test)]
#[path = "../../test/dispatch/config/tool_timeout.rs"]
mod config_tool_timeout_test;

#[cfg(test)]
#[path = "../../test/dispatch/config/ui_policy.rs"]
mod config_ui_policy_test;

// endregion: --- Tests
