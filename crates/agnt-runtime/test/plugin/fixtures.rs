//! Fixture discovery for the plugin journey.
//!
//! These helpers read a scenario config and the plugin directories it points the
//! host at. They need no plugin engine, so they run in the fast unit suite and
//! pin the fixture contract before the host exists.

use std::path::{Path, PathBuf};

use crate::plugin::discovery::{MOD_SCRIPT, discover_plugins};

use super::Result;

/// The scenario configs the journey loads.
pub(super) const SCENARIOS: [&str; 10] = [
    "tools",
    "on-prompt",
    "on-prompt-fail-open",
    "on-prompt-budget",
    "agent-stop",
    "lifecycle",
    "lifecycle-failing",
    "shell-out",
    "broken-alongside",
    "mermaid",
];

/// The fixtures directory of this crate.
pub(super) fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("test/plugin/fixtures")
}

/// The config a journey scenario loads.
pub(super) fn config(scenario: &str) -> PathBuf {
    dir().join(format!("config-{scenario}.toml"))
}

/// The plugin directory `config_path` points the host at.
///
/// The fixtures declare `[plugins].path` relative to their own directory, so this
/// is the same resolution the runtime performs.
pub(super) fn plugin_dir(config_path: &Path) -> Result<PathBuf> {
    let timeout = crate::config::plugin_load::resolve_cmd_timeout(
        config_path,
        &crate::utils::env_map::process_env(),
    )?;
    let config = crate::config::PluginConfig::load_from(
        config_path,
        &crate::config::cmd_refs::ProcessCmdRunner::new(timeout),
    )?;
    Ok(config.plugins.resolve_dir(config_dir(config_path)?, None))
}

/// The plugin directories the config's own plugin directory holds, in discovery
/// order.
pub(super) fn declared_plugins(config_path: &Path) -> Result<Vec<PathBuf>> {
    Ok(discover_plugins(&plugin_dir(config_path)?))
}

/// The `on_prompt_budget_tokens` a scenario config declares.
pub(super) fn declared_budget(config_path: &Path) -> Result<u32> {
    let text = std::fs::read_to_string(config_path)?;
    let value: toml::Value = toml::from_str(&text)?;
    let declared = value
        .get("on_prompt_budget_tokens")
        .and_then(toml::Value::as_integer)
        .and_then(|tokens| u32::try_from(tokens).ok());
    declared.ok_or_else(|| {
        format!(
            "{} must declare a positive on_prompt_budget_tokens",
            config_path.display()
        )
        .into()
    })
}

// region:    --- Support

/// The directory the config file lives in.
fn config_dir(config_path: &Path) -> Result<&Path> {
    config_path
        .parent()
        .ok_or_else(|| format!("{} must name a config directory", config_path.display()).into())
}

/// The name of one plugin directory.
fn plugin_name(plugin: &Path) -> String {
    plugin
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

// endregion: --- Support

// region:    --- Tests

/// Every scenario the journey loads names a real config, and every plugin that
/// config's directory holds declares a real `MOD_SCRIPT`. A journey that fails to
/// build a fixture must fail here first, where the reason is the fixture itself.
#[test]
fn test_plugin_fixtures_every_scenario_declares_existing_scripts() -> Result<()> {
    // -- Setup & Fixtures & Exec & Check
    for scenario in SCENARIOS {
        let config_path = config(scenario);
        assert!(
            config_path.exists(),
            "missing scenario config: {}",
            config_path.display()
        );
        let plugins = declared_plugins(&config_path)?;
        assert!(
            !plugins.is_empty(),
            "scenario '{scenario}' must hold at least one plugin"
        );
        for plugin in plugins {
            let script = plugin.join(MOD_SCRIPT);
            assert!(
                script.exists(),
                "scenario '{scenario}' holds a plugin without its {MOD_SCRIPT}: {}",
                plugin.display()
            );
        }
    }
    Ok(())
}

/// Every script except the intentionally broken one declares the manifest the
/// host parses. The broken script stays undeclarable on purpose, so its own
/// parse failure is what the journey observes.
#[test]
fn test_plugin_fixtures_every_healthy_script_declares_a_manifest() -> Result<()> {
    // -- Setup & Fixtures & Exec & Check
    for scenario in SCENARIOS {
        for plugin in declared_plugins(&config(scenario))? {
            if plugin_name(&plugin) == "broken" {
                continue;
            }
            let text = std::fs::read_to_string(plugin.join(MOD_SCRIPT))?;
            assert!(
                text.contains("def plugin_manifest"),
                "{} must declare its manifest",
                plugin.display()
            );
        }
    }
    Ok(())
}

/// The budget scenario declares its own budget, and it is not the built-in
/// default: a journey that asserted the default would pass on a host that
/// ignored the file.
#[test]
fn test_plugin_fixtures_the_budget_scenario_declares_a_non_default_budget() -> Result<()> {
    // -- Setup & Fixtures & Exec
    let budget = declared_budget(&config("on-prompt-budget"))?;

    // -- Check
    assert_ne!(
        budget,
        crate::plugin::on_prompt::ON_PROMPT_BUDGET_TOKENS,
        "the budget scenario must not rely on the built-in default"
    );
    Ok(())
}

/// The broken plugin sorts before the healthy one, so the journey proves the host
/// keeps loading past the failure instead of stopping at it.
#[test]
fn test_plugin_fixtures_the_broken_plugin_precedes_a_healthy_one() -> Result<()> {
    // -- Setup & Fixtures
    let config_path = config("broken-alongside");

    // -- Exec
    let names: Vec<String> = declared_plugins(&config_path)?
        .iter()
        .map(|plugin| plugin_name(plugin))
        .collect();

    // -- Check
    assert_eq!(
        names,
        vec!["broken".to_string(), "greeter".to_string()],
        "the broken plugin must load first, the healthy one after it"
    );
    Ok(())
}

// endregion: --- Tests
