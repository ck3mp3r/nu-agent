use super::runtime_build;
use agnt_runtime::config::Config;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// ============================================================================
// Persona Model Precedence Tests - Fix for persona model override bug
// ============================================================================

#[test]
fn apply_persona_model_overrides_plugin_config() -> Result<()> {
    use std::collections::HashMap;

    let mut config = Config {
        provider: "openai".to_string(),
        model: "gpt-4o".to_string(),
        provider_kind: None,
        ..Config::default()
    };

    // Build a minimal plugin config with the required provider
    let mut models = HashMap::new();
    models.insert(
        "default".to_string(),
        agnt_runtime::config::ModelRoleConfig {
            model: "openai/gpt-4o".to_string(),
            ..Default::default()
        },
    );
    let mut providers = HashMap::new();
    providers.insert(
        "github-copilot".to_string(),
        agnt_runtime::config::ProviderConfig {
            name: None,
            api_key: None,
            base_url: None,
            provider: None,
            preamble: None,
            catalog: None,
            models: HashMap::new(),
        },
    );
    let plugin_config = agnt_runtime::config::PluginConfig {
        models,
        providers,
        compaction: None,
        agents: Default::default(),
        a2a_enabled: None,
        mode: None,
        on_prompt_budget_tokens: None,
        session_store: None,
        vault: None,
        models_cache: None,
        permissions: None,
        mcp: None,
        theme: None,
        clipboard_mode: None,
        highlight_languages: None,
        plugins: agnt_runtime::config::PluginsConfig::default(),
        paths: None,
    };

    let applied = runtime_build::apply_persona_model(
        &mut config,
        Some(&plugin_config),
        Some("github-copilot/claude-opus-4.6"),
        false,
    );

    let applied = applied.map_err(|e| format!("{e:?}"))?;
    assert!(applied, "Should apply persona model");
    assert_eq!(config.provider, "github-copilot");
    assert_eq!(config.model, "claude-opus-4.6");
    assert_eq!(config.provider_kind, None);
    Ok(())
}

#[test]
fn apply_persona_model_cli_wins() -> Result<()> {
    let mut config = Config {
        provider: "openai".to_string(),
        model: "gpt-4o".to_string(),
        provider_kind: None,
        ..Config::default()
    };

    let applied = runtime_build::apply_persona_model(
        &mut config,
        None,
        Some("github-copilot/claude-opus-4.6"),
        true, // CLI model was provided
    );

    let applied = applied.map_err(|e| format!("{e:?}"))?;
    assert!(!applied, "Should NOT apply persona model when CLI provided");
    assert_eq!(config.provider, "openai", "Config should be unchanged");
    assert_eq!(config.model, "gpt-4o", "Config should be unchanged");
    Ok(())
}

#[test]
fn apply_persona_model_no_slash_ignored() -> Result<()> {
    let mut config = Config {
        provider: "openai".to_string(),
        model: "gpt-4o".to_string(),
        provider_kind: None,
        ..Config::default()
    };

    let applied =
        runtime_build::apply_persona_model(&mut config, None, Some("just-a-model"), false);

    assert!(
        applied.is_err(),
        "Should error when no plugin config and no slash"
    );
    Ok(())
}

#[test]
fn apply_persona_model_none_preserves_config() -> Result<()> {
    let mut config = Config {
        provider: "openai".to_string(),
        model: "gpt-4o".to_string(),
        provider_kind: None,
        ..Config::default()
    };

    let applied = runtime_build::apply_persona_model(&mut config, None, None, false);

    let applied = applied.map_err(|e| format!("{e:?}"))?;
    assert!(!applied, "Should NOT apply when persona model is None");
    assert_eq!(config.provider, "openai", "Config should be unchanged");
    assert_eq!(config.model, "gpt-4o", "Config should be unchanged");
    Ok(())
}

#[test]
fn apply_persona_model_clears_provider_kind() -> Result<()> {
    use std::collections::HashMap;

    let mut config = Config {
        provider: "openai".to_string(),
        model: "gpt-4o".to_string(),
        provider_kind: Some("openai".to_string()),
        ..Config::default()
    };

    // Build a minimal plugin config with the required provider
    let mut models = HashMap::new();
    models.insert(
        "default".to_string(),
        agnt_runtime::config::ModelRoleConfig {
            model: "openai/gpt-4o".to_string(),
            ..Default::default()
        },
    );
    let mut providers = HashMap::new();
    providers.insert(
        "anthropic".to_string(),
        agnt_runtime::config::ProviderConfig {
            name: None,
            api_key: None,
            base_url: None,
            provider: None,
            preamble: None,
            catalog: None,
            models: HashMap::new(),
        },
    );
    let plugin_config = agnt_runtime::config::PluginConfig {
        models,
        providers,
        compaction: None,
        agents: Default::default(),
        a2a_enabled: None,
        mode: None,
        on_prompt_budget_tokens: None,
        session_store: None,
        vault: None,
        models_cache: None,
        permissions: None,
        mcp: None,
        theme: None,
        clipboard_mode: None,
        highlight_languages: None,
        plugins: agnt_runtime::config::PluginsConfig::default(),
        paths: None,
    };

    let applied = runtime_build::apply_persona_model(
        &mut config,
        Some(&plugin_config),
        Some("anthropic/claude-sonnet-4-20250514"),
        false,
    );

    let applied = applied.map_err(|e| format!("{e:?}"))?;
    assert!(applied, "Should apply persona model");
    assert_eq!(config.provider, "anthropic");
    assert_eq!(config.model, "claude-sonnet-4-20250514");
    assert_eq!(
        config.provider_kind, None,
        "provider_kind should be cleared"
    );
    Ok(())
}

/// WHEN the persona's model value carries the level suffix, THE per-model
/// preamble SHALL still apply: the lookup runs on the resolved bare model
/// name, not on the raw spec the suffix rides.
#[test]
fn apply_persona_model_levelled_spec_keeps_the_model_preamble() -> Result<()> {
    use std::collections::HashMap;

    // -- Setup & Fixtures: a per-model preamble and a `#low` persona value.
    // `claude-sonnet-4-6` reasons and rig lists `low`; a model that does not
    // reason refuses the suffix at resolve.
    let mut config = Config::default();
    let mut models = HashMap::new();
    models.insert(
        "default".to_string(),
        agnt_runtime::config::ModelRoleConfig {
            model: "anthropic/claude-sonnet-4-6".to_string(),
            ..Default::default()
        },
    );
    let mut providers = HashMap::new();
    providers.insert(
        "anthropic".to_string(),
        agnt_runtime::config::ProviderConfig {
            models: HashMap::from([(
                "claude-sonnet-4-6".to_string(),
                agnt_runtime::config::ModelConfig {
                    preamble: Some("You are Claude Sonnet.".to_string()),
                    ..Default::default()
                },
            )]),
            ..Default::default()
        },
    );
    let plugin_config = agnt_runtime::config::PluginConfig {
        models,
        providers,
        ..Default::default()
    };

    // -- Exec
    let applied = runtime_build::apply_persona_model(
        &mut config,
        Some(&plugin_config),
        Some("anthropic/claude-sonnet-4-6#low"),
        false,
    );

    // -- Check
    let applied = applied.map_err(|e| format!("{e:?}"))?;
    assert!(applied, "the levelled persona model should apply");
    assert_eq!(
        config.model, "claude-sonnet-4-6",
        "the suffix never reaches the model"
    );
    assert_eq!(
        config.preamble,
        Some("You are Claude Sonnet.".to_string()),
        "a levelled spec must still find its per-model preamble"
    );
    Ok(())
}
