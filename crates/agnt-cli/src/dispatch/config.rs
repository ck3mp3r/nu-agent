//! The clap flags' own resolution: the runtime config, UI policy, log surface,
//! theme, session store, and tool timeout a run resolves from `AgentArgs`.

use std::path::Path;
use std::time::Duration;

use agnt_render::ThemeName;
use agnt_runtime::config::StoreType;
use agnt_runtime::config::{self, Config, PluginConfig};
use agnt_runtime::conversation::mode_logic::AgentMode;
use agnt_runtime::session::RigStoreConfig;
use agnt_runtime::utils::process_env;
use agnt_tty::policy::{UiPolicy, Verbosity};
use agnt_tty::{LogFormat, LogSurface};
use agnt_tui::ClipboardMode;

use crate::error::{Error, Result};
use crate::{AgentArgs, UiArgs};

use super::mode_policy::ModePolicy;

// region:    --- AgentArgs: Impls

impl AgentArgs {
    /// Resolve the runtime config and plugin config from config.toml and the
    /// flags this run carries.
    ///
    /// `config_path` is the config file the entry point discovered from the
    /// resolved [`Paths`](agnt_runtime::config::Paths); this method never
    /// re-derives it.
    ///
    /// `a2a_session` marks the session the a2a subcommand starts: it always runs
    /// the A2A server, so its plugin config is marked a2a-capable even when
    /// config.toml stays silent. Other entry points pass `false` and keep
    /// config.toml's value.
    ///
    /// Resolution pipeline:
    /// 1. Load `PluginConfig` from config.toml and resolve the active model role.
    ///    `--model` selects the role; otherwise `models.default` is used.
    /// 2. Apply the flag overrides (temperature, max-context/output-tokens, etc.).
    /// 3. Mark the plugin config a2a-capable for an a2a session.
    /// 4. Validate and return.
    pub(crate) fn resolve_config(
        &self,
        config_path: &Path,
        a2a_session: bool,
    ) -> Result<(Config, PluginConfig)> {
        let (mut config, mut plugin_config) =
            config::resolve_startup_config(config_path, self.model.as_deref())
                .map_err(map_config_load_error)?;

        self.apply_overrides(&mut config);

        if a2a_session {
            plugin_config.a2a_enabled = Some(true);
        }

        config
            .validate()
            .map_err(|msg| Error::Custom(format!("Config validation failed: {msg}")))?;

        Ok((config, plugin_config))
    }

    /// Apply the flag overrides to `config` (highest precedence).
    pub(crate) fn apply_overrides(&self, config: &mut Config) {
        if let Some(api_key) = &self.api_key {
            config.api_key = Some(api_key.clone());
        }
        if let Some(base_url) = &self.base_url {
            config.base_url = Some(base_url.clone());
        }
        if let Some(plugin_path) = &self.plugin_path {
            config.plugin_path = Some(plugin_path.clone());
        }
        if let Some(temperature) = self.temperature {
            config.temperature = Some(temperature);
        }
        if let Some(max_context) = self.max_context_tokens.and_then(|v| u32::try_from(v).ok()) {
            config.max_context_tokens = Some(max_context);
        }
        if let Some(max_output) = self.max_output_tokens.and_then(|v| u32::try_from(v).ok()) {
            config.max_output_tokens = Some(max_output);
        }
        if let Some(max_turns) = self.max_turns {
            config.max_tool_turns = Some(max_turns);
        }

        // --repetition-guard: enable/disable repetition guard ("on"/"off").
        if let Some(val) = &self.repetition_guard {
            config.repetition_guard = match val.as_str() {
                "on" => Some(true),
                "off" => Some(false),
                _ => None,
            };
        }
    }

    /// The UI policy the `--quiet` / `--verbose` flags ask for in `mode`.
    pub(crate) fn ui_policy(&self, mode: AgentMode) -> UiPolicy {
        let quiet = self.quiet;
        let verbosity = if quiet {
            Verbosity::Quiet
        } else {
            match self.verbose {
                0 => Verbosity::Normal,
                1 => Verbosity::Verbose,
                2 => Verbosity::VeryVerbose,
                _ => Verbosity::Trace,
            }
        };
        UiPolicy {
            quiet,
            verbosity,
            tier: mode.content_tier(verbosity),
        }
    }

    /// The log surface `--log-format` selects in `mode`.
    ///
    /// The flag's default is the mode's own: the headless standing log is read by a
    /// collector, so it writes JSON; every other mode paints rows a human reads. An
    /// explicit flag wins in both directions — a headless run can ask for the text
    /// rows, and a TTY run can ask for JSON to pipe.
    ///
    /// `is_tty` is stderr's own answer, read at the surface's own boundary: the
    /// surface paints colour and a spinner only where a terminal takes them.
    pub(crate) fn log_surface(&self, mode: AgentMode, is_tty: bool) -> LogSurface {
        let format = self.log_format.unwrap_or(if mode == AgentMode::Headless {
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

    /// The session store type: the `--store` flag, then `config_value`, then the
    /// `StoreType` default.
    pub(crate) fn store_type(&self, config_value: Option<StoreType>) -> Result<StoreType> {
        match self.store.as_deref() {
            Some(s) => s
                .parse()
                .map_err(|e: String| Error::Custom(format!("Invalid --store value: {e}"))),
            None => Ok(config_value.unwrap_or_default()),
        }
    }

    /// The session store the `agent session` commands open: the `--store` flag's
    /// type over the store path the resolved paths carry.
    pub(crate) fn open_session_store(&self) -> Result<RigStoreConfig> {
        let store_type = self.store_type(resolve_session_store_type_from_config())?;
        let config = PluginConfig::load_bootstrap().unwrap_or_default();
        let paths = config::Paths::resolve_for_process(config.paths.as_ref())
            .map_err(|e| Error::Custom(format!("Failed to resolve application paths: {e}")))?;
        Ok(RigStoreConfig::new(store_type).with_store_path(paths.store_path))
    }

    /// The tool execution timeout `--tool-timeout` asks for.
    pub(crate) fn tool_timeout(&self) -> Result<Duration> {
        match self.tool_timeout.as_deref() {
            Some(s) => parse_duration(s).map_err(Error::Custom),
            None => Ok(Duration::from_secs(30)),
        }
    }

    /// Refuse a flag whose surface the selected mode does not have.
    ///
    /// `--log-format` selects the headless log's line shape. The TTY transcript is
    /// text by definition, so the flag has no meaning there and a run that passes
    /// both is refused instead of silently ignoring one of them.
    pub(crate) fn ensure_log_format_served(&self, mode: AgentMode) -> Result<()> {
        if mode == AgentMode::Tty && self.log_format.is_some() {
            return Err(Error::Custom(
                "--log-format serves the headless log; it cannot accompany --mode tty".to_string(),
            ));
        }
        Ok(())
    }
}

// endregion: --- AgentArgs: Impls

// region:    --- UiArgs: Impls

impl UiArgs {
    /// Resolve the effective TUI theme name with precedence:
    /// 1. `--theme` CLI flag (validated; unknown value = error)
    /// 2. `theme` in config.toml (unknown value = ignored with a log warning)
    /// 3. Saved preference file (written by the picker)
    /// 4. Default: CatppuccinMocha
    pub(crate) fn theme_name(
        &self,
        plugin_config: &PluginConfig,
        theme_path: &Path,
    ) -> Result<ThemeName> {
        if let Some(flag) = self.theme.as_deref() {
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

    /// Resolve the clipboard backend with precedence:
    /// 1. `--clipboard` CLI flag (validated; unknown value = error)
    /// 2. `clipboard_mode` in config.toml (unknown value = ignored with a log warning)
    /// 3. `auto`: the environment selects the backend
    pub(crate) fn clipboard_mode(&self, plugin_config: &PluginConfig) -> Result<ClipboardMode> {
        if let Some(flag) = self.clipboard.as_deref() {
            return ClipboardMode::from_name(flag).ok_or_else(|| {
                Error::Custom(format!(
                    "Unknown clipboard mode: '{flag}'. Valid values: {}",
                    valid_clipboard_values()
                ))
            });
        }

        if let Some(raw) = plugin_config.clipboard_mode.as_deref() {
            if let Some(mode) = ClipboardMode::from_name(raw) {
                return Ok(mode);
            }
            log::warn!("Unknown clipboard mode in config.toml: '{raw}'; using auto");
        }

        Ok(ClipboardMode::Auto)
    }
}

// endregion: --- UiArgs: Impls

// region:    --- Functions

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

/// Resolve the session store type from `AGENT_SESSION_STORE_TYPE`, then the
/// `[session_store]` config block.
///
/// Unlike [`AgentArgs::resolve_config`], this needs no model role, so commands
/// that only touch the session store work without a full config.
pub(crate) fn resolve_session_store_type_from_config() -> Option<StoreType> {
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

/// Every valid `--theme` value, in picker order, joined with `, `.
pub(crate) fn valid_theme_values() -> String {
    ThemeName::all()
        .iter()
        .map(|name| name.kebab_name())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Every valid `--clipboard` value, joined with `, `.
pub(crate) fn valid_clipboard_values() -> String {
    ClipboardMode::all()
        .iter()
        .map(|mode| mode.as_name())
        .collect::<Vec<_>>()
        .join(", ")
}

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

// endregion: --- Functions

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/dispatch/config/cli_flags.rs"]
mod config_cli_flags_test;

#[cfg(test)]
#[path = "../../test/dispatch/config/clipboard.rs"]
mod config_clipboard_test;

#[cfg(test)]
#[path = "../../test/dispatch/config/config_errors.rs"]
mod config_errors_test;

#[cfg(test)]
#[path = "../../test/dispatch/config/log_surface.rs"]
mod config_log_surface_test;

#[cfg(test)]
#[path = "../../test/dispatch/config/mode.rs"]
mod config_mode_test;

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
