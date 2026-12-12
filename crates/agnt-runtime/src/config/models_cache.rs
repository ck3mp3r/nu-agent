use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Local cache of the models.dev database.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct ModelsCache {
    #[serde(flatten)]
    pub providers: HashMap<String, ProviderSpec>,
}

/// Specification for a single model provider.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct ProviderSpec {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub env: Vec<String>,
    pub api: Option<String>,
    #[serde(default)]
    pub models: HashMap<String, ModelSpec>,
}

/// Specification for a single model.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct ModelSpec {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub tool_call: bool,
    pub limit: ModelLimit,
    pub cost: Option<ModelCost>,
    pub modalities: Option<Modalities>,
    /// The reasoning effort levels the row lists, in listed order.
    ///
    /// models.dev carries them as `values` of the `effort` entries in
    /// `reasoning_options`. Entries of type `budget_tokens` and `toggle` parse
    /// but surface nothing here. A row that lists no effort level parses to an
    /// empty list, so a cache file written before the key existed still loads.
    /// Some rows list `none` among the values: it means reasoning off, and it
    /// keeps its listed position rather than being dropped or filtered.
    ///
    /// A rewrite collapses the array: the levels come back as one `effort`
    /// entry, and the row's `budget_tokens`, `toggle`, and unknown entries do
    /// not survive it. `agent models sync` refetches them.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "deserialize_reasoning_levels",
        serialize_with = "serialize_reasoning_levels"
    )]
    pub reasoning_options: Vec<String>,
}

/// Token limits for a model.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct ModelLimit {
    pub context: u32,
    pub output: u32,
    /// The most input tokens one request may send, as models.dev lists it.
    /// `None` when the row does not list `limit.input`.
    #[serde(default)]
    pub input: Option<u32>,
}

/// Cost for a model, in USD per million tokens.
///
/// The models cache parses models.dev's `cost` object into this, and a
/// per-model `pricing` block in config.toml parses into it too.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct ModelCost {
    pub input: f64,
    pub output: f64,
    #[serde(default)]
    pub cache_read: Option<f64>,
    #[serde(default)]
    pub cache_write: Option<f64>,
}

/// Input/output modalities supported by a model.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Modalities {
    #[serde(default)]
    pub input: Vec<String>,
    #[serde(default)]
    pub output: Vec<String>,
}

/// Errors that can occur during models cache operations.
#[derive(Debug)]
pub enum ModelsCacheError {
    NotFound(PathBuf),
    Parse(serde_json::Error),
    Io(std::io::Error),
    Http(String),
}

impl std::fmt::Display for ModelsCacheError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound(p) => write!(f, "models cache not found at {}", p.display()),
            Self::Parse(e) => write!(f, "failed to parse models cache: {e}"),
            Self::Io(e) => write!(f, "IO error: {e}"),
            Self::Http(e) => write!(f, "HTTP error fetching models cache: {e}"),
        }
    }
}

impl std::error::Error for ModelsCacheError {}

impl ModelsCache {
    /// Load the models cache from the resolved path
    /// ([`Paths::models_cache_path`](crate::config::Paths::models_cache_path)).
    pub fn load_from(path: &Path) -> Result<Self, ModelsCacheError> {
        if !path.exists() {
            return Err(ModelsCacheError::NotFound(path.to_path_buf()));
        }
        let contents = std::fs::read_to_string(path).map_err(ModelsCacheError::Io)?;
        let cache: ModelsCache =
            serde_json::from_str(&contents).map_err(ModelsCacheError::Parse)?;
        Ok(cache)
    }

    /// Fetch the latest models.dev database and store it at the resolved path
    /// ([`Paths::models_cache_path`](crate::config::Paths::models_cache_path)).
    pub fn fetch_and_store(path: &Path) -> Result<Self, ModelsCacheError> {
        let client = reqwest::blocking::Client::new();
        let response = client
            .get("https://models.dev/api.json")
            .send()
            .map_err(|e| ModelsCacheError::Http(e.to_string()))?
            .text()
            .map_err(|e| ModelsCacheError::Http(e.to_string()))?;
        let cache: ModelsCache =
            serde_json::from_str(&response).map_err(ModelsCacheError::Parse)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(ModelsCacheError::Io)?;
        }
        let pretty = serde_json::to_string_pretty(&cache).map_err(ModelsCacheError::Parse)?;
        std::fs::write(path, pretty).map_err(ModelsCacheError::Io)?;
        Ok(cache)
    }

    /// The cache section for `provider`.
    ///
    /// `provider` is a cache key as models.dev spells it. A config block
    /// reaches a section through its declared `catalog` (see
    /// `PluginConfig::cache_section`); this lookup does no name mapping.
    pub fn provider_spec(&self, provider: &str) -> Option<&ProviderSpec> {
        self.providers.get(provider)
    }

    /// Get the spec for a specific provider/model combination.
    pub fn get_spec(&self, provider: &str, model: &str) -> Option<&ModelSpec> {
        self.provider_spec(provider)?.models.get(model)
    }

    /// List all models, optionally filtered by provider.
    ///
    /// The filter matches cache keys exactly: `Some("ollama")` lists nothing,
    /// because models.dev files no local-ollama section. Each row is labelled
    /// with the key the caller asked for.
    pub fn list_models<'a>(
        &'a self,
        provider: Option<&'a str>,
    ) -> Vec<(&'a str, &'a str, &'a ModelSpec)> {
        let mut result = Vec::new();
        if let Some(p) = provider {
            if let Some(spec) = self.provider_spec(p) {
                for (model_id, model_spec) in &spec.models {
                    result.push((p, model_id.as_str(), model_spec));
                }
            }
        } else {
            for (provider_id, provider_spec) in &self.providers {
                for (model_id, model_spec) in &provider_spec.models {
                    result.push((provider_id.as_str(), model_id.as_str(), model_spec));
                }
            }
        }
        result
    }
}

// region:    --- Support

/// One entry of a row's `reasoning_options` array.
///
/// A `budget_tokens` entry carries `min`/`max` and a `toggle` entry carries
/// nothing but its kind, so neither yields a level word.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ReasoningOption {
    Effort {
        #[serde(default)]
        values: Vec<String>,
    },
    BudgetTokens {},
    Toggle {},
    /// A kind models.dev adds after this build; it yields no level word.
    #[serde(other)]
    Unsupported,
}

/// A row's levels, carried back as one `effort` entry.
///
/// The words round-trip; the entry array does not. A row that listed several
/// entries comes back as this one, and the `budget_tokens` and `toggle`
/// entries — which surface nothing — are not written.
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ReasoningEffortEntry<'a> {
    Effort { values: &'a [String] },
}

fn deserialize_reasoning_levels<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let entries = Vec::<ReasoningOption>::deserialize(deserializer)?;
    Ok(entries
        .into_iter()
        .flat_map(|entry| match entry {
            ReasoningOption::Effort { values } => values,
            ReasoningOption::BudgetTokens {}
            | ReasoningOption::Toggle {}
            | ReasoningOption::Unsupported => Vec::new(),
        })
        .collect())
}

fn serialize_reasoning_levels<S>(levels: &[String], serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    [ReasoningEffortEntry::Effort { values: levels }].serialize(serializer)
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/config/models_cache.rs"]
mod models_cache_test;

#[cfg(test)]
#[path = "../../test/config/models_cache/reasoning.rs"]
mod reasoning_test;

// endregion: --- Tests
