//! The identity a model switch reports: `provider/model` with an optional
//! `#<level>` suffix.

use super::*;

use rig::completion::{Effort, Reasoning};

use crate::config::ModelRoleConfig;
use crate::config::models_cache::{ModelLimit, ModelSpec, ProviderSpec};

// region:    --- Fixtures

/// A plugin config whose `openai` cache section holds one row `model` that
/// lists `levels` as its reasoning levels.
fn plugin_config_with_levels(model: &str, levels: &[&str]) -> PluginConfig {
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
        models_cache: Some(models_cache(&[ProviderSpec {
            id: "openai".to_string(),
            name: "OpenAI".to_string(),
            env: Vec::new(),
            api: None,
            models: HashMap::from([(model.to_string(), row)]),
        }])),
        ..PluginConfig::default()
    }
}

// endregion: --- Fixtures

// region:    --- format_model_identity

/// Without reasoning the identity is the bare `provider/model`.
#[test]
fn test_picker_format_model_identity_without_reasoning_is_bare() {
    // -- Exec
    let identity = format_model_identity("openai", "gpt-5.4", None);

    // -- Check
    assert_eq!(identity, "openai/gpt-5.4");
}

/// An effort renders the level word rig spells it with.
#[test]
fn test_picker_format_model_identity_with_effort_uses_the_level_word() {
    // -- Exec
    let identity =
        format_model_identity("openai", "gpt-5.4", Some(&Reasoning::Effort(Effort::XHigh)));

    // -- Check
    assert_eq!(identity, "openai/gpt-5.4#xhigh");
}

/// Reasoning off renders the word `none`.
#[test]
fn test_picker_format_model_identity_with_off_uses_none() {
    // -- Exec
    let identity = format_model_identity("openai", "gpt-5.4", Some(&Reasoning::Off));

    // -- Check
    assert_eq!(identity, "openai/gpt-5.4#none");
}

/// The identity an active model reports parses back to the same provider,
/// model, and reasoning.
#[test]
fn test_picker_format_model_identity_round_trips_through_resolve_model() -> Result<()> {
    // -- Setup & Fixtures: the row lists `none` and the levels below it.
    let plugin_config = plugin_config_with_levels("gpt-5.4", &["none", "low", "high"]);
    let cases = [
        (None, "openai/gpt-5.4"),
        (Some(Reasoning::Effort(Effort::Low)), "openai/gpt-5.4#low"),
        (Some(Reasoning::Off), "openai/gpt-5.4#none"),
    ];

    // -- Exec & Check
    for (reasoning, expected) in cases {
        let identity = format_model_identity("openai", "gpt-5.4", reasoning.as_ref());
        assert_eq!(
            identity, expected,
            "the identity must render the level word"
        );
        let config = plugin_config
            .resolve_model(&ModelRoleConfig {
                model: identity.clone(),
                ..ModelRoleConfig::default()
            })
            .map_err(|e| format!("{identity} must parse back: {e}"))?;
        assert_eq!(config.provider, "openai");
        assert_eq!(config.model, "gpt-5.4");
        assert_eq!(config.reasoning, reasoning, "{identity} must round-trip");
    }
    Ok(())
}

// endregion: --- format_model_identity
