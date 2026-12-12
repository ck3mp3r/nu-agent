//! The picker catalog's reasoning levels: what each row hands the level popup.

use super::*;

use std::collections::HashMap;

use crate::config::models_cache::{ModelLimit, ModelSpec, ProviderSpec};
use crate::config::{ModelConfig, ProviderConfig};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// A plugin config whose `openai` block declares `models`.
fn openai_block(models: &[&str]) -> PluginConfig {
    let models: HashMap<String, ModelConfig> = models
        .iter()
        .map(|model| ((*model).to_string(), ModelConfig::default()))
        .collect();
    PluginConfig {
        providers: HashMap::from([(
            "openai".to_string(),
            ProviderConfig {
                models,
                ..ProviderConfig::default()
            },
        )]),
        ..PluginConfig::default()
    }
}

/// An `openai` cache section filing `model`, with the levels it lists.
fn openai_section(model: &str, levels: &[&str]) -> ProviderSpec {
    ProviderSpec {
        id: "openai".to_string(),
        name: "OpenAI".to_string(),
        env: Vec::new(),
        api: None,
        models: HashMap::from([(
            model.to_string(),
            ModelSpec {
                id: model.to_string(),
                name: model.to_uppercase(),
                tool_call: true,
                limit: ModelLimit {
                    context: 400_000,
                    output: 128_000,
                    input: None,
                },
                cost: None,
                modalities: None,
                reasoning_options: levels.iter().map(|level| (*level).to_string()).collect(),
            },
        )]),
    }
}

/// The picker carries the levels each cache row lists, `none` included: the
/// model list keeps one row per model, and the level popup is the surface that
/// spends them.
#[test]
fn test_picker_catalog_carries_the_levels_each_row_lists() -> Result<()> {
    // -- Setup & Fixtures: one levelled row, the gpt-5.4 shape, and one plain.
    let cache = ModelsCache {
        providers: HashMap::from([
            (
                "openai".to_string(),
                openai_section("gpt-5.4", &["none", "low", "high"]),
            ),
            ("plain".to_string(), openai_section("plain-model", &[])),
        ]),
    };
    let config = openai_block(&["gpt-5.4", "plain-model"]);

    // -- Exec
    let options = build_model_picker_catalog(
        Some(&cache),
        &config,
        &agnt_kernel::ActiveModel::new("openai/gpt-5.4"),
    );

    // -- Check
    let levelled = options
        .iter()
        .find(|option| option.model == "gpt-5.4")
        .ok_or("gpt-5.4 should be listed")?;
    assert_eq!(
        levelled.levels,
        vec!["none", "low", "high"],
        "the row's levels reach the option in catalog order, `none` kept"
    );
    assert_eq!(
        levelled.display, "openai / GPT-5.4",
        "the model row's display is unchanged by the levels"
    );
    let plain = options
        .iter()
        .find(|option| option.model == "plain-model")
        .ok_or("plain-model should be listed")?;
    assert!(
        plain.levels.is_empty(),
        "a row that lists no levels carries none"
    );
    Ok(())
}

/// WHEN the active model carries a reasoning level, THE catalog SHALL still
/// mark that model's row active: the level is data beside the bare identity,
/// not a suffix the compare would have to strip.
#[test]
fn test_picker_catalog_marks_the_active_model_of_a_levelled_identity() -> Result<()> {
    // -- Setup & Fixtures: the active model runs at `high`.
    let cache = ModelsCache {
        providers: HashMap::from([(
            "openai".to_string(),
            openai_section("gpt-5.4", &["none", "high"]),
        )]),
    };
    let config = openai_block(&["gpt-5.4"]);

    // -- Exec
    let options = build_model_picker_catalog(
        Some(&cache),
        &config,
        &agnt_kernel::ActiveModel {
            model: "openai/gpt-5.4".to_string(),
            level: Some("high".to_string()),
        },
    );

    // -- Check
    let row = options
        .iter()
        .find(|option| option.model == "gpt-5.4")
        .ok_or("gpt-5.4 should be listed")?;
    assert!(
        row.active,
        "the row of the active model must be marked, whatever level it runs at"
    );
    Ok(())
}
