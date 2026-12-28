//! The picker's model read: a fresh models.dev cache read over the held
//! provider blocks.

use super::*;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::catalog::PickerCatalog;
use crate::config::models_cache::{ModelLimit, ModelSpec, ProviderSpec};
use crate::config::{ModelConfig, ProviderConfig};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The wording the read logs when the cache file cannot be read or parsed.
const WARN_FRAGMENT: &str = "failed to load the models cache for the picker refresh";

// region:    --- Fixtures

/// An `ollama-cloud` section filing `llama3` with the name, limits, price, and
/// levels given.
fn ollama_section(name: &str, context: u32, output: u32) -> ProviderSpec {
    ProviderSpec {
        id: "ollama-cloud".to_string(),
        name: "Ollama Cloud".to_string(),
        env: Vec::new(),
        api: None,
        models: HashMap::from([(
            "llama3".to_string(),
            ModelSpec {
                id: "llama3".to_string(),
                name: name.to_string(),
                tool_call: true,
                limit: ModelLimit {
                    context,
                    output,
                    input: None,
                },
                cost: Some(ModelCost {
                    input: 3.0,
                    output: 15.0,
                    cache_read: None,
                    cache_write: None,
                }),
                modalities: None,
                reasoning_options: vec!["low".to_string(), "high".to_string()],
            },
        )]),
    }
}

/// The held configuration: one `ollama` block declaring the `ollama-cloud`
/// section, with a snapshot cache attached as the loader attaches one.
fn snapshot_config() -> PluginConfig {
    PluginConfig {
        providers: HashMap::from([(
            "ollama".to_string(),
            ProviderConfig {
                catalog: Some("ollama-cloud".to_string()),
                models: HashMap::from([("llama3".to_string(), ModelConfig::default())]),
                ..ProviderConfig::default()
            },
        )]),
        models_cache: Some(ModelsCache {
            providers: HashMap::from([(
                "ollama-cloud".to_string(),
                ollama_section("Llama 3", 8_192, 2_048),
            )]),
        }),
        ..PluginConfig::default()
    }
}

/// A catalog reading its models over `config`, re-opening the cache file at
/// `cache_path`.
fn catalog_over(config: PluginConfig, cache_path: PathBuf) -> PickerCatalog {
    PickerCatalog::default()
        .with_startup_config(Some(Arc::new(config)))
        .with_models_cache_path(Some(cache_path))
}

/// Every warning record captured on this thread since the test set up, cleared
/// as it is read.
fn warnings() -> Vec<String> {
    let found = std::cell::RefCell::new(Vec::new());
    testing_logger::validate(|logs| {
        *found.borrow_mut() = logs
            .iter()
            .filter(|log| log.level == log::Level::Warn)
            .map(|log| log.body.clone())
            .collect();
    });
    found.into_inner()
}

/// The captured warnings whose message names this read's failure.
fn refresh_warnings() -> Vec<String> {
    warnings()
        .into_iter()
        .filter(|body| body.contains(WARN_FRAGMENT))
        .collect()
}

// endregion: --- Fixtures

// region:    --- list_models

/// WHEN the cache file is missing, THE PickerCatalog::list_models function
/// SHALL keep the snapshot catalog in silence.
#[test]
fn test_catalog_list_models_missing_file_keeps_snapshot() -> Result<()> {
    // -- Setup & Fixtures: the cache path names a file that was never written.
    testing_logger::setup();
    let dir = tempfile::tempdir()?;
    let config = snapshot_config();
    let expected = config.model_picker_catalog(&ActiveModel::new(""));
    let catalog = catalog_over(config, dir.path().join("models.json"));

    // -- Exec
    let rows = catalog.list_models();

    // -- Check
    assert_eq!(
        rows, expected,
        "a missing cache keeps the last known-good catalog"
    );
    assert!(
        warnings().is_empty(),
        "a missing cache is kept in silence: {:?}",
        warnings()
    );
    Ok(())
}

/// WHEN the cache path names a directory, THE PickerCatalog::list_models
/// function SHALL keep the snapshot catalog and log one warning.
///
/// `read_to_string` fails on a directory, so the path produces the `Io` arm
/// rather than a miss.
#[test]
fn test_catalog_list_models_io_error_keeps_snapshot() -> Result<()> {
    // -- Setup & Fixtures
    testing_logger::setup();
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("models.json");
    std::fs::create_dir(&path)?;
    let config = snapshot_config();
    let expected = config.model_picker_catalog(&ActiveModel::new(""));
    let catalog = catalog_over(config, path);

    // -- Exec
    let rows = catalog.list_models();

    // -- Check
    assert_eq!(rows, expected, "an unreadable cache keeps the snapshot");
    let logged = refresh_warnings();
    assert_eq!(
        logged.len(),
        1,
        "the read warns once about the unreadable cache: {logged:?}"
    );
    Ok(())
}

/// WHEN the cache file is not valid JSON, THE PickerCatalog::list_models
/// function SHALL keep the snapshot catalog and log one warning.
#[test]
fn test_catalog_list_models_parse_error_keeps_snapshot() -> Result<()> {
    // -- Setup & Fixtures: a lone brace cannot parse.
    testing_logger::setup();
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("models.json");
    std::fs::write(&path, "{")?;
    let config = snapshot_config();
    let expected = config.model_picker_catalog(&ActiveModel::new(""));
    let catalog = catalog_over(config, path);

    // -- Exec
    let rows = catalog.list_models();

    // -- Check
    assert_eq!(rows, expected, "an unparsable cache keeps the snapshot");
    let logged = refresh_warnings();
    assert_eq!(
        logged.len(),
        1,
        "the read warns once about the unparsable cache: {logged:?}"
    );
    Ok(())
}

/// THE PickerCatalog::list_models function SHALL return no row for a catalog
/// built by `Default`.
#[test]
fn test_catalog_list_models_default_yields_empty() {
    // -- Setup & Fixtures
    testing_logger::setup();
    let catalog = PickerCatalog::default();

    // -- Exec
    let rows = catalog.list_models();

    // -- Check
    assert!(
        rows.is_empty(),
        "a catalog with no configuration lists nothing: {rows:?}"
    );
}

/// THE row set SHALL name only the providers the held configuration declares,
/// even when the fresh cache files more.
#[test]
fn test_catalog_list_models_omits_unconfigured_providers() -> Result<()> {
    // -- Setup & Fixtures: the file lists an `openai` section the
    // configuration declares no block for, and renames the held row so the
    // fresh read is visible.
    testing_logger::setup();
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("models.json");
    let fresh = ModelsCache {
        providers: HashMap::from([
            (
                "ollama-cloud".to_string(),
                ollama_section("Llama 3 Fresh", 200_000, 64_000),
            ),
            (
                "openai".to_string(),
                ProviderSpec {
                    id: "openai".to_string(),
                    name: "OpenAI".to_string(),
                    env: Vec::new(),
                    api: None,
                    models: HashMap::from([(
                        "gpt-4".to_string(),
                        ModelSpec {
                            id: "gpt-4".to_string(),
                            name: "GPT-4".to_string(),
                            tool_call: true,
                            limit: ModelLimit {
                                context: 128_000,
                                output: 4_096,
                                input: None,
                            },
                            cost: None,
                            modalities: None,
                            reasoning_options: Vec::new(),
                        },
                    )]),
                },
            ),
        ]),
    };
    std::fs::write(&path, serde_json::to_string(&fresh)?)?;
    let catalog = catalog_over(snapshot_config(), path);

    // -- Exec
    let rows = catalog.list_models();

    // -- Check
    assert!(
        rows.iter().all(|row| row.provider == "ollama"),
        "only a provider the configuration declares may be listed: {rows:?}"
    );
    let row = rows.first().ok_or("the catalog must hold llama3")?;
    assert_eq!(row.identity, "ollama/llama3");
    assert_eq!(
        row.display, "ollama / Llama 3 Fresh",
        "the row metadata comes from the fresh file"
    );
    assert_eq!(row.context_window, Some(200_000));
    Ok(())
}

// endregion: --- list_models

// region:    --- model_picker_catalog_with

/// THE PluginConfig::model_picker_catalog function SHALL return the same rows
/// as `model_picker_catalog_with` over its own snapshot.
#[test]
fn test_picker_model_picker_catalog_with_matches_delegation() -> Result<()> {
    // -- Setup & Fixtures: a held snapshot, no cache at all, and a model only a
    // configured price prices.
    let priced = PluginConfig {
        providers: HashMap::from([(
            "ollama".to_string(),
            ProviderConfig {
                models: HashMap::from([(
                    "llama3.3".to_string(),
                    ModelConfig {
                        pricing: Some(ModelCost {
                            input: 0.5,
                            output: 1.5,
                            cache_read: None,
                            cache_write: None,
                        }),
                        ..ModelConfig::default()
                    },
                )]),
                ..ProviderConfig::default()
            },
        )]),
        ..PluginConfig::default()
    };
    let cacheless = PluginConfig {
        providers: HashMap::from([(
            "alpha".to_string(),
            ProviderConfig {
                models: HashMap::from([("m".to_string(), ModelConfig::default())]),
                ..ProviderConfig::default()
            },
        )]),
        ..PluginConfig::default()
    };
    let active = ActiveModel::new("ollama/llama3");

    // -- Exec & Check
    for config in [snapshot_config(), priced, cacheless] {
        let delegated = config.model_picker_catalog(&active);
        let explicit = config.model_picker_catalog_with(&active, config.models_cache.as_ref());
        assert_eq!(
            explicit, delegated,
            "the delegate must derive the rows the explicit call derives"
        );
    }
    Ok(())
}

// endregion: --- model_picker_catalog_with
