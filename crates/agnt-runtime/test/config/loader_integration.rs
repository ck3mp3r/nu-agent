//! Integration tests for `resolve_startup_config`.
//!
//! These tests load a real config.toml and resolve it through
//! `Vault::auto_select`, so they are gated behind the `integration` feature.
//! Each test that resolves the startup config forces the env-only vault
//! backend, so config load never probes the OS keychain.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::{resolve_role_config, resolve_startup_config};
use crate::config::models_cache::{ModelLimit, ModelSpec, ModelsCache, ProviderSpec};
use crate::config::test::support::load_config;
use crate::utils::env_map::EnvMap;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

#[test]
fn test_loader_resolve_startup_config_resolves_default_role() -> Result<()> {
    // -- Setup & Fixtures
    force_env_only_vault();
    let dir = TempDir::new()?;
    let path = write_config(dir.path(), DEFAULT_CONFIG)?;

    // -- Exec
    let (config, plugin_config) =
        resolve_startup_config(&path, None).map_err(|e| format!("should resolve config: {e}"))?;

    // -- Check
    assert_eq!(config.provider, "ollama");
    assert_eq!(config.model, "llama3");
    assert_eq!(config.base_url.as_deref(), Some("http://localhost:11434"));
    assert!(
        plugin_config.models.contains_key("default"),
        "the loaded plugin config must carry the default role"
    );
    Ok(())
}

#[test]
fn test_loader_resolve_startup_config_literal_override_wins_over_default() -> Result<()> {
    // -- Setup & Fixtures
    force_env_only_vault();
    let dir = TempDir::new()?;
    let path = write_config(dir.path(), MULTI_ROLE_CONFIG)?;

    // -- Exec
    let (config, _) = resolve_startup_config(&path, Some("ollama/llama3:70b"))
        .map_err(|e| format!("should resolve config: {e}"))?;

    // -- Check
    assert_eq!(config.provider, "ollama");
    assert_eq!(config.model, "llama3:70b");
    Ok(())
}

#[test]
fn test_loader_resolve_startup_config_role_label_override() -> Result<()> {
    // -- Setup & Fixtures
    force_env_only_vault();
    let dir = TempDir::new()?;
    let path = write_config(dir.path(), MULTI_ROLE_CONFIG)?;

    // -- Exec
    let (config, _) = resolve_startup_config(&path, Some("heavy"))
        .map_err(|e| format!("should resolve config: {e}"))?;

    // -- Check
    assert_eq!(config.provider, "ollama");
    assert_eq!(config.model, "llama3:70b");
    Ok(())
}

/// WHEN a config.toml role's model value carries the level suffix, THE loaded
/// config SHALL resolve the level and keep the bare model name.
#[test]
fn test_loader_config_toml_role_model_carries_the_level_suffix() -> Result<()> {
    // -- Setup & Fixtures: the role comes from config.toml; the cache row that
    // decides the level is injected, so the test never reads the user's cache.
    let dir = TempDir::new()?;
    let path = write_config(dir.path(), LEVELLED_ROLE_CONFIG)?;
    let mut plugin_config = load_config(&path).map_err(|e| format!("should load config: {e:?}"))?;
    plugin_config.models_cache = Some(models_cache_with_levels(
        "gpt-5.4",
        &["none", "low", "medium", "high", "xhigh"],
    ));

    // -- Exec
    let config = resolve_role_config(&plugin_config, Some("default"), &EnvMap::new())
        .map_err(|e| format!("should resolve config: {e}"))?;

    // -- Check
    assert_eq!(config.provider, "openai");
    assert_eq!(
        config.model, "gpt-5.4",
        "the suffix never reaches the model name"
    );
    assert_eq!(
        config.reasoning,
        Some(rig::completion::Reasoning::Effort(
            rig::completion::Effort::Low
        )),
        "the role's model value resolves its level"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

const DEFAULT_CONFIG: &str = r#"
[models.default]
model = "ollama/llama3"

[providers.ollama]
base_url = "http://localhost:11434"
"#;

const MULTI_ROLE_CONFIG: &str = r#"
[models.default]
model = "ollama/llama3"

[models.heavy]
model = "ollama/llama3:70b"

[providers.ollama]
base_url = "http://localhost:11434"
"#;

/// A role whose model value carries the reasoning level suffix.
const LEVELLED_ROLE_CONFIG: &str = r#"
[models.default]
model = "openai/gpt-5.4#low"
"#;

fn write_config(dir: &Path, contents: &str) -> Result<PathBuf> {
    let path = dir.join("config.toml");
    std::fs::write(&path, contents)?;
    Ok(path)
}

/// A models cache holding one `openai` row for `model` whose reasoning levels
/// are `levels`, so a test decides the answer without a models.json on disk.
fn models_cache_with_levels(model: &str, levels: &[&str]) -> ModelsCache {
    let row = ModelSpec {
        id: model.to_string(),
        name: model.to_string(),
        tool_call: true,
        limit: ModelLimit {
            context: 400_000,
            output: 128_000,
            input: None,
        },
        cost: None,
        modalities: None,
        reasoning_options: levels.iter().map(|level| (*level).to_string()).collect(),
    };
    ModelsCache {
        providers: HashMap::from([(
            "openai".to_string(),
            ProviderSpec {
                id: "openai".to_string(),
                name: "OpenAI".to_string(),
                env: Vec::new(),
                api: None,
                models: HashMap::from([(model.to_string(), row)]),
            },
        )]),
    }
}

/// Force the env-only vault backend so config load never probes the OS keychain.
///
/// nextest runs each test in its own process, so mutating the process
/// environment here cannot race with another test.
fn force_env_only_vault() {
    // SAFETY: nextest gives each test its own process, so no other thread
    // reads the environment concurrently.
    unsafe { std::env::set_var("AGENT_VAULT_BACKEND", "env") };
}

// endregion: --- Test Support
