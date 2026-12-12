//! The `#<level>` suffix: parse, validation, and the `Config.reasoning` field.

use super::*;

use rig::completion::{Effort, Reasoning};

use crate::config::Config;
use crate::config::models_cache::{ModelLimit, ModelSpec, ModelsCache, ProviderSpec};

/// The tail every bad-word error carries: the words a level may name.
const EXPECTED_WORDS: &str =
    "Expected 'none' (reasoning off) or one of: minimal, low, medium, high, xhigh, max";

// region:    --- Fixtures

/// A plugin config whose `openai` block serves a cache section holding one row
/// `model` that lists `levels` as its reasoning levels.
fn config_with_levels(model: &str, levels: &[&str]) -> PluginConfig {
    let row = ModelSpec {
        id: model.to_string(),
        name: model.to_string(),
        tool_call: true,
        limit: ModelLimit {
            context: 128_000,
            output: 4_096,
            input: None,
        },
        cost: None,
        modalities: None,
        reasoning_options: levels.iter().map(|level| (*level).to_string()).collect(),
    };
    PluginConfig {
        providers: HashMap::from([(
            "openai".to_string(),
            ProviderConfig {
                api_key: Some("sk-test".to_string()),
                ..ProviderConfig::default()
            },
        )]),
        models_cache: Some(ModelsCache {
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
        }),
        ..PluginConfig::default()
    }
}

/// Resolve `spec` through the plugin config's one model-spec parser.
fn resolve(plugin_config: &PluginConfig, spec: &str) -> core::result::Result<Config, String> {
    plugin_config.resolve_model(&ModelRoleConfig {
        model: spec.to_string(),
        ..ModelRoleConfig::default()
    })
}

/// The error `spec` resolves to, which the test expects.
fn resolve_error(plugin_config: &PluginConfig, spec: &str) -> Result<String> {
    match resolve(plugin_config, spec) {
        Ok(config) => Err(format!("{spec} should fail resolution, got {config:?}").into()),
        Err(err) => Ok(err),
    }
}

// endregion: --- Fixtures

// region:    --- Suffix parse

/// A level word the row lists sets the effort and never reaches the model name.
#[test]
fn test_resolve_model_level_sets_the_reasoning_effort() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = config_with_levels("gpt-5.4", &["none", "low", "medium", "high", "xhigh"]);

    // -- Exec
    let config = resolve(&plugin_config, "openai/gpt-5.4#high")?;

    // -- Check
    assert_eq!(config.provider, "openai");
    assert_eq!(
        config.model, "gpt-5.4",
        "the suffix must not reach the model name"
    );
    assert_eq!(config.reasoning, Some(Reasoning::Effort(Effort::High)));
    Ok(())
}

/// A bare spec selects no reasoning: the API's own default applies.
#[test]
fn test_resolve_model_bare_spec_sets_no_reasoning() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = config_with_levels("gpt-5.4", &["none", "high"]);

    // -- Exec
    let config = resolve(&plugin_config, "openai/gpt-5.4")?;

    // -- Check
    assert_eq!(config.provider, "openai");
    assert_eq!(config.model, "gpt-5.4");
    assert_eq!(config.reasoning, None, "a bare spec selects no reasoning");
    Ok(())
}

/// A multi-part model id carries no `#`, so it parses exactly as before.
#[test]
fn test_resolve_model_multipart_id_without_hash_parses_unchanged() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = PluginConfig::default();

    // -- Exec
    let config = resolve(&plugin_config, "github-copilot/anthropic/claude-sonnet-4")?;

    // -- Check
    assert_eq!(config.provider, "github-copilot");
    assert_eq!(config.model, "anthropic/claude-sonnet-4");
    assert_eq!(config.reasoning, None);
    Ok(())
}

/// The first `#` starts the level, so a later `#` sits inside the level word.
#[test]
fn test_resolve_model_first_hash_starts_the_level() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = config_with_levels("gpt-5.4", &["high"]);

    // -- Exec
    let err = resolve_error(&plugin_config, "openai/gpt-5.4#high#extra")?;

    // -- Check
    assert!(
        err.contains("'high#extra'"),
        "the first '#' must start the level: {err}"
    );
    Ok(())
}

// endregion: --- Suffix parse

// region:    --- Effort validation

/// A level the row does not list fails, naming the model and what it lists.
#[test]
fn test_resolve_model_unlisted_level_is_an_error() -> Result<()> {
    // -- Setup & Fixtures: the gemini-4-hydrogen shape starts at `low`.
    let plugin_config =
        config_with_levels("gemini-4-hydrogen", &["low", "medium", "high", "xhigh"]);

    // -- Exec
    let err = resolve_error(&plugin_config, "openai/gemini-4-hydrogen#minimal")?;

    // -- Check
    assert!(
        err.contains("gemini-4-hydrogen"),
        "the error must name the model: {err}"
    );
    assert!(
        err.contains("lists low, medium, high, xhigh"),
        "the error must list the row's levels in order: {err}"
    );
    Ok(())
}

/// A model neither the cache nor rig's catalog describes refuses an effort
/// word at resolve: its encode would refuse it mid-turn.
#[test]
fn test_resolve_model_uncovered_model_refuses_an_effort() -> Result<()> {
    // -- Setup & Fixtures: a local-server model neither source lists.
    let plugin_config = PluginConfig::default();

    // -- Exec
    let err = resolve_error(&plugin_config, "ollama/qwen3.8:27b-mlx#high")?;

    // -- Check
    assert!(
        err.contains("has no reasoning facts"),
        "the error must name the reason: {err}"
    );
    assert!(
        err.contains("Remove the '#high' suffix"),
        "the error must name the fix: {err}"
    );
    Ok(())
}

/// The uncovered model refuses `none` the same way.
#[test]
fn test_resolve_model_uncovered_model_refuses_none() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = PluginConfig::default();

    // -- Exec
    let err = resolve_error(&plugin_config, "ollama/qwen3.8:27b-mlx#none")?;

    // -- Check
    assert!(
        err.contains("has no reasoning facts") && err.contains("Remove the '#none' suffix"),
        "an uncovered model refuses the off word too: {err}"
    );
    Ok(())
}

/// Without a suffix the uncovered model resolves exactly as before.
#[test]
fn test_resolve_model_uncovered_model_without_suffix_resolves() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = PluginConfig::default();

    // -- Exec
    let config = resolve(&plugin_config, "ollama/qwen3.8:27b-mlx")?;

    // -- Check
    assert_eq!(config.provider, "ollama");
    assert_eq!(config.model, "qwen3.8:27b-mlx");
    assert_eq!(config.reasoning, None);
    Ok(())
}

/// A row whose levels are empty lists nothing, so every effort word fails.
#[test]
fn test_resolve_model_row_without_levels_refuses_an_effort() -> Result<()> {
    // -- Setup & Fixtures: a non-reasoning model.
    let plugin_config = config_with_levels("gpt-4", &[]);

    // -- Exec
    let err = resolve_error(&plugin_config, "openai/gpt-4#high")?;

    // -- Check
    assert!(
        err.contains("gpt-4"),
        "the error must name the model: {err}"
    );
    assert!(
        err.contains("no reasoning levels"),
        "the error must say the row lists none: {err}"
    );
    Ok(())
}

// endregion: --- Effort validation

// region:    --- rig's builtin row

/// A level rig's builtin row lists passes at resolve.
#[test]
fn test_resolve_model_rig_row_listed_level_passes() -> Result<()> {
    // -- Setup & Fixtures: no cache; rig files the model.
    let plugin_config = PluginConfig::default();

    // -- Exec
    let config = resolve(&plugin_config, "anthropic/claude-sonnet-4-6#high")?;

    // -- Check
    assert_eq!(config.model, "claude-sonnet-4-6");
    assert_eq!(config.reasoning, Some(Reasoning::Effort(Effort::High)));
    Ok(())
}

/// A level rig's builtin row does not list refuses at resolve, naming what the
/// row lists.
#[test]
fn test_resolve_model_rig_row_unlisted_level_refuses() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = PluginConfig::default();

    // -- Exec
    let err = resolve_error(&plugin_config, "anthropic/claude-sonnet-4-6#minimal")?;

    // -- Check
    assert!(
        err.contains("does not offer reasoning level 'minimal'")
            && err.contains("lists low, medium, high, max"),
        "the error must name the row's levels: {err}"
    );
    Ok(())
}

/// `none` passes where rig's builtin row can disable reasoning.
#[test]
fn test_resolve_model_rig_row_none_passes_when_it_can_disable() -> Result<()> {
    // -- Setup & Fixtures: the row carries a toggle, so off is allowed.
    let plugin_config = PluginConfig::default();

    // -- Exec
    let config = resolve(&plugin_config, "anthropic/claude-sonnet-4-6#none")?;

    // -- Check
    assert_eq!(config.reasoning, Some(Reasoning::Off));
    Ok(())
}

/// A budget-only row refuses an effort word at resolve, naming the budget rule.
#[test]
fn test_resolve_model_rig_budget_row_refuses_an_effort() -> Result<()> {
    // -- Setup & Fixtures: rig files this row with a budget, no levels.
    let plugin_config = PluginConfig::default();

    // -- Exec
    let err = resolve_error(&plugin_config, "anthropic/claude-haiku-4-5#high")?;

    // -- Check
    assert!(
        err.contains("takes a reasoning budget, not an effort level"),
        "the error must name the budget rule: {err}"
    );
    Ok(())
}

// endregion: --- rig's builtin row

// region:    --- Off validation

/// `none` on a row that lists it selects reasoning off.
#[test]
fn test_resolve_model_none_sets_reasoning_off() -> Result<()> {
    // -- Setup & Fixtures: the gpt-5.4 shape lists `none`.
    let plugin_config = config_with_levels("gpt-5.4", &["none", "low", "high"]);

    // -- Exec
    let config = resolve(&plugin_config, "openai/gpt-5.4#none")?;

    // -- Check
    assert_eq!(config.model, "gpt-5.4");
    assert_eq!(config.reasoning, Some(Reasoning::Off));
    Ok(())
}

/// `none` on a row that does not list it fails: the model cannot switch
/// reasoning off.
#[test]
fn test_resolve_model_none_on_a_row_without_none_is_an_error() -> Result<()> {
    // -- Setup & Fixtures: the gemini-4-hydrogen shape lists no `none`.
    let plugin_config =
        config_with_levels("gemini-4-hydrogen", &["low", "medium", "high", "xhigh"]);

    // -- Exec
    let err = resolve_error(&plugin_config, "openai/gemini-4-hydrogen#none")?;

    // -- Check
    assert!(
        err.contains("gemini-4-hydrogen"),
        "the error must name the model: {err}"
    );
    assert!(
        err.contains("cannot disable reasoning"),
        "the error must say the model cannot disable reasoning: {err}"
    );
    Ok(())
}

/// `none` on a model the cache does not list but rig does is decided by rig's
/// row: `gpt-4o` does not reason, so the off word passes as it does at encode.
#[test]
fn test_resolve_model_none_on_a_rig_row_that_cannot_reason_passes() -> Result<()> {
    // -- Setup & Fixtures: the cache holds gpt-5.4 only; rig files gpt-4o.
    let plugin_config = config_with_levels("gpt-5.4", &["none", "high"]);

    // -- Exec
    let config = resolve(&plugin_config, "openai/gpt-4o#none")?;

    // -- Check
    assert_eq!(config.model, "gpt-4o");
    assert_eq!(config.reasoning, Some(Reasoning::Off));
    Ok(())
}

// endregion: --- Off validation

// region:    --- Bad words

/// A word that is no level word fails, naming the words that are.
#[test]
fn test_resolve_model_unknown_word_is_an_error() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = config_with_levels("gpt-5.4", &["none", "high"]);

    // -- Exec
    let err = resolve_error(&plugin_config, "openai/gpt-5.4#turbo")?;

    // -- Check
    assert!(
        err.contains("'turbo'"),
        "the error must name the word: {err}"
    );
    assert!(
        err.contains(EXPECTED_WORDS),
        "the error must name the words a level may use: {err}"
    );
    Ok(())
}

/// An empty level draws the same error as any other bad word.
#[test]
fn test_resolve_model_empty_level_is_a_bad_word() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = config_with_levels("gpt-5.4", &["none", "high"]);

    // -- Exec
    let empty = resolve_error(&plugin_config, "openai/gpt-5.4#")?;

    // -- Check
    assert!(
        empty.contains("Invalid reasoning level"),
        "an empty level is a bad word: {empty}"
    );
    assert!(
        empty.contains(EXPECTED_WORDS),
        "an empty level draws the same words: {empty}"
    );
    Ok(())
}

// endregion: --- Bad words
