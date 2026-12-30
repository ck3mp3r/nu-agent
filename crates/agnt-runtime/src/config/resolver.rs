use rig::catalog::{Catalog, ReasoningSupport};
use rig::completion::{Effort, Reasoning};
use serde::Deserialize;
use serde::de::value::{Error as DeError, StrDeserializer};

use crate::utils::env_map::{EnvMap, process_env};

use super::models_cache::ModelSpec;
use super::{Config, ModelRoleConfig, PluginConfig};

impl PluginConfig {
    /// The models-cache section this provider block's endpoint serves.
    ///
    /// The block's declared `catalog` wins; otherwise the block name is its
    /// own section key. There is no cross-name mapping: a block named `ollama`
    /// reaches no cache section unless it declares `catalog = "ollama-cloud"`.
    ///
    /// Every cache lookup resolves through here, so the picker, the pricing
    /// ladder, and the limits fill cannot drift apart.
    pub fn cache_section<'a>(&'a self, provider: &'a str) -> &'a str {
        self.providers
            .get(provider)
            .and_then(|provider_config| provider_config.catalog.as_deref())
            .unwrap_or(provider)
    }

    /// Resolve a model role configuration to runtime Config.
    ///
    /// The `role_config.model` field must be in `"provider/model"` format:
    /// - Provider: extracted from first part before `/`
    /// - Model: everything after first `/` (may contain additional `/` characters)
    ///
    /// # Examples
    /// - `"openai/gpt-4"` → provider: `"openai"`, model: `"gpt-4"`
    /// - `"github-copilot/anthropic/claude-sonnet-4-20250514"` → provider: `"github-copilot"`, model: `"anthropic/claude-sonnet-4-20250514"`
    ///
    /// The model half may carry a `#<level>` suffix (`"openai/gpt-5.4#high"`):
    /// the first `#` starts the level, `none` selects reasoning off, and every
    /// other level word selects that effort. The suffix never reaches
    /// `Config.model`; it lands on `Config.reasoning`.
    ///
    /// # Resolution order (last wins)
    /// 1. `Config::from_env(provider_name, model_name)` — env vars (lowest priority)
    /// 2. Provider config — `api_key`, `base_url`, `provider_kind`
    /// 3. Model config — `temperature`, `limits` (context/output) from `ProviderConfig.models.<name>`
    /// 4. Role config — all `ModelRoleConfig` fields override model config (highest priority)
    ///
    /// # Arguments
    /// * `role_config` - Per-role model configuration including the model spec and overrides
    ///
    /// # Returns
    /// Resolved Config with provider, model, and merged settings from all sources
    ///
    /// # Errors
    /// - Missing `/` separator in model spec
    /// - Empty provider or model name
    pub fn resolve_model(&self, role_config: &ModelRoleConfig) -> Result<Config, String> {
        self.resolve_model_with(role_config, &process_env())
    }

    /// Resolve a model role configuration against an explicit environment map.
    ///
    /// Same resolution order as [`PluginConfig::resolve_model`], but environment
    /// lookups read `env` instead of the process environment.
    pub fn resolve_model_with(
        &self,
        role_config: &ModelRoleConfig,
        env: &EnvMap,
    ) -> Result<Config, String> {
        let model_spec = &role_config.model;

        // Split on first '/' only - provider is first part, model is everything after
        let (provider_name, model_and_level) = model_spec.split_once('/').ok_or_else(|| {
            format!("Invalid model specification '{model_spec}'. Expected 'provider/model' format")
        })?;

        // The first '#' in the model half starts the reasoning level.
        let (model_name, level_word) = match model_and_level.split_once('#') {
            Some((model, word)) => (model, Some(word)),
            None => (model_and_level, None),
        };

        // Validate non-empty parts
        if provider_name.is_empty() {
            return Err("Provider name cannot be empty".to_string());
        }
        if model_name.is_empty() {
            return Err("Model name cannot be empty".to_string());
        }

        // The level the suffix names, checked against the model's cache row.
        let reasoning = match level_word {
            Some(word) => Some(self.reasoning_for_level(provider_name, model_name, word)?),
            None => None,
        };

        // Look up provider configuration (optional — provider block not required)
        let provider_config = self.providers.get(provider_name);
        let model_config = provider_config.and_then(|pc| pc.models.get(model_name));

        log::debug!(
            "resolve_model: spec={model_spec} provider={provider_name} model={model_name} config_found={}",
            model_config.is_some()
        );

        // Step 1: Start with env-based config for this provider/model (lowest priority)
        let mut config = Config::from_env(env, provider_name, model_name);
        config.reasoning = reasoning;

        // The cache section this block serves: its declared `catalog`, else its
        // name. Resolved once here so every consumer reads the same key.
        config.catalog = Some(self.cache_section(provider_name).to_string());

        // Step 2: Merge provider-level settings (if provider block exists)
        if let Some(pc) = provider_config
            && let Some(provider_kind) = &pc.provider
        {
            config.provider_kind = Some(provider_kind.clone());
        }
        // Only merge the provider config key when env vars did not provide one.
        // Env vars outrank the config file; without this guard the config's
        // `store:openai` reference would clobber an env-provided raw key.
        if let Some(pc) = provider_config
            && config.api_key.is_none()
            && let Some(api_key) = &pc.api_key
        {
            config.api_key = Some(api_key.clone());
        }
        // When the provider block exists but omits `api_key`, and no env var
        // supplied one, default to the vault entry for the provider element
        // name. This makes `agent provider auth login <name>` sufficient
        // without an explicit config line.
        if provider_config.is_some()
            && let Some(vault) = &self.vault
            && config.api_key.is_none()
            && let Some(resolved) = vault.resolve(&format!("store:{provider_name}"))
        {
            config.api_key = Some(resolved);
        }
        if let Some(pc) = provider_config
            && let Some(base_url) = &pc.base_url
        {
            config.base_url = Some(base_url.clone());
        }

        // Step 3: Merge model-specific settings (if model exists in config)
        if let Some(model_cfg) = model_config {
            if let Some(temp) = model_cfg.temperature {
                config.temperature = Some(temp);
            }
            if let Some(limits) = &model_cfg.limit {
                if let Some(context) = limits.context {
                    config.max_context_tokens = Some(context);
                }
                if let Some(output) = limits.output {
                    config.max_output_tokens = Some(output);
                }
            }
            // The pricing ladder's config outcome: the user's price for the
            // model. It wins over the catalog row.
            if let Some(pricing) = &model_cfg.pricing {
                config.pricing = Some(pricing.clone());
            }
        }

        // Step 4: Apply role-level config overrides (highest priority within resolve_model)
        if let Some(temp) = role_config.temperature {
            config.temperature = Some(temp);
        }
        if let Some(t) = role_config.max_tokens {
            config.max_tokens = Some(t);
        }
        if let Some(ctx) = role_config.max_context_tokens {
            config.max_context_tokens = Some(ctx);
        }
        if let Some(out) = role_config.max_output_tokens {
            config.max_output_tokens = Some(out);
        }
        if let Some(t) = role_config.max_tool_turns {
            config.max_tool_turns = Some(t);
        }
        if let Some(b) = role_config.max_tool_result_bytes {
            config.max_tool_result_bytes = Some(b);
        }
        if let Some(b) = role_config.max_image_bytes {
            config.max_image_bytes = Some(b);
        }
        if let Some(edge) = role_config.max_image_edge_px {
            config.max_image_edge_px = Some(edge);
        }
        if let Some(pixels) = role_config.max_image_pixels {
            config.max_image_pixels = Some(pixels);
        }
        if let Some(c) = role_config.max_tool_calls_per_subturn {
            config.max_tool_calls_per_subturn = Some(c);
        }
        if let Some(m) = role_config.model_context_tokens {
            config.model_context_tokens = Some(m);
        }
        if let Some(t) = role_config.context_warning_threshold {
            config.context_warning_threshold = Some(t);
        }
        if let Some(p) = &role_config.additional_params {
            config.additional_params = Some(p.clone());
        }
        if let Some(r) = role_config.read_timeout_secs {
            config.read_timeout_secs = Some(r);
        }
        if let Some(r) = role_config.max_retries {
            config.max_retries = Some(r);
        }
        if let Some(r) = role_config.retry_base_delay_ms {
            config.retry_base_delay_ms = Some(r);
        }
        if let Some(r) = &role_config.output_budget_empty_remedy {
            config.output_budget_empty_remedy = Some(r.clone());
        }
        if let Some(r) = &role_config.output_budget_remedy_mode {
            config.output_budget_remedy_mode = Some(r.clone());
        }
        if let Some(r) = role_config.output_budget_raise_enabled {
            config.output_budget_raise_enabled = Some(r);
        }
        if let Some(r) = role_config.output_budget_raise_multiplier {
            config.output_budget_raise_multiplier = Some(r);
        }
        if let Some(r) = role_config.output_budget_raise_cap {
            config.output_budget_raise_cap = Some(r);
        }
        if let Some(r) = role_config.repetition_guard {
            config.repetition_guard = Some(r);
        }

        // Resolve secret store references (e.g. "store:openai" → actual key).
        // Only a `store:` prefix triggers a lookup — a raw key from an env var
        // or a literal config value is used as-is.
        if let Some(vault) = &self.vault
            && let Some(api_key) = &config.api_key
            && api_key.starts_with("store:")
            && let Some(resolved) = vault.resolve(api_key)
        {
            config.api_key = Some(resolved);
        }

        // Resolve explicit `env:VAR_NAME` references (e.g. "env:MY_KEY").
        // This covers non-standard env var names that from_env() does not read.
        // When the env var is absent, clear the key so the reference string
        // never leaks through as an api_key.
        if let Some(api_key) = &config.api_key
            && let Some(var_name) = api_key.strip_prefix("env:")
        {
            match env.get(var_name) {
                Some(value) => config.api_key = Some(value.clone()),
                None => {
                    log::warn!(
                        "resolve_model: env reference '{var_name}' for provider '{provider_name}' is not set — no api_key"
                    );
                    config.api_key = None;
                }
            }
        }

        // Apply models.json cache specs (fill missing values only)
        if let Some(cache) = &self.models_cache
            && let Some(spec) = cache.get_spec(self.cache_section(provider_name), model_name)
        {
            if config.max_context_tokens.is_none() {
                config.max_context_tokens = Some(spec.limit.context);
            }
            if config.max_output_tokens.is_none() {
                config.max_output_tokens = Some(spec.limit.output);
            }
            if config.model_context_tokens.is_none() {
                config.model_context_tokens = Some(spec.limit.context as usize);
            }
            // Clamp the final resolved max_output_tokens to the cache's known
            // output cap. Unset → filled above (unchanged); explicit lower →
            // preserved; explicit higher → clamped down to the cache limit.
            config.max_output_tokens = config.max_output_tokens.map(|v| v.min(spec.limit.output));
        }

        // Forward global plugin config fields (not model-specific).
        // Only apply plugin config value when env var didn't set it.
        if config.a2a_enabled.is_none() {
            config.a2a_enabled = self.a2a_enabled;
        }

        // Forward session_store_type from plugin config (env var already checked)
        if config.session_store_type.is_none() {
            config.session_store_type = self.session_store.as_ref().map(|s| s.store_type);
        }

        Ok(config)
    }

    /// The reasoning the spec's level `word` selects for `provider`/`model`.
    ///
    /// `none` means reasoning off; every other level word maps to
    /// [`Reasoning::Effort`]. The facts the resolver holds narrow the answer, so
    /// resolve and rig's encode agree: the models cache row first, else rig's
    /// builtin catalog row for the same `provider/model`. A row that lists the
    /// level takes it; a row that does not refuses, with a message saying what
    /// the row does take; `none` passes only where the row can disable
    /// reasoning. A model neither source describes refuses every level word —
    /// its encode would refuse it mid-turn — and the message names the fix.
    fn reasoning_for_level(
        &self,
        provider: &str,
        model: &str,
        word: &str,
    ) -> Result<Reasoning, String> {
        let reasoning = parse_level_word(provider, model, word)?;
        let is_off = word == LEVEL_OFF;

        if let Some(row) = self
            .models_cache
            .as_ref()
            .and_then(|cache| cache.get_spec(self.cache_section(provider), model))
        {
            if is_off && !row.lists_level(LEVEL_OFF) {
                return Err(cannot_disable_message(model));
            }
            if let Reasoning::Effort(effort) = &reasoning
                && !row.lists_level(effort.as_str())
            {
                return Err(format!(
                    "Model '{model}' does not offer reasoning level '{word}': its catalog row \
                     lists {}",
                    row.listed_levels()
                ));
            }
            return Ok(reasoning);
        }

        // No cache row: rig's own row for the same reference decides, so the
        // answer here is the one its encode would give.
        let Ok(resolved) = Catalog::builtin().resolve(&format!("{provider}/{model}")) else {
            return Err(format!(
                "Model '{model}' has no reasoning facts: neither the models cache nor rig's \
                 catalog describes it. Remove the '#{word}' suffix."
            ));
        };
        let support = &resolved.spec.reasoning;
        if support.refusal(&reasoning).is_none() {
            return Ok(reasoning);
        }
        if is_off {
            return Err(cannot_disable_message(model));
        }
        Err(format!(
            "Model '{model}' does not offer reasoning level '{word}': its catalog row {}",
            rig_row_takes(support)
        ))
    }
}

// region:    --- ModelSpec

impl ModelSpec {
    /// Whether the row lists `word` among its reasoning levels.
    fn lists_level(&self, word: &str) -> bool {
        self.reasoning_options.iter().any(|level| level == word)
    }

    /// The levels the row lists, as the refusal names them.
    fn listed_levels(&self) -> String {
        if self.reasoning_options.is_empty() {
            "no reasoning levels".to_string()
        } else {
            self.reasoning_options.join(", ")
        }
    }
}

// endregion: --- ModelSpec

// region:    --- Support

/// The level word that disables reasoning, as the spec and the catalog spell it.
///
/// The copilot fork relays the same word as the raw `reasoning_effort` value,
/// and the picker renders it as the identity suffix.
pub(crate) const LEVEL_OFF: &str = "none";

/// rig's effort words, lowest first: every level word besides [`LEVEL_OFF`].
const EFFORT_WORDS: [Effort; 6] = [
    Effort::Minimal,
    Effort::Low,
    Effort::Medium,
    Effort::High,
    Effort::XHigh,
    Effort::Max,
];

/// The effort `word` names, by the serde name rig spells its variants with.
pub(crate) fn parse_effort(word: &str) -> Option<Effort> {
    Effort::deserialize(StrDeserializer::<DeError>::new(word)).ok()
}

/// The level `word` names, or the error listing the words a level may use.
fn parse_level_word(provider: &str, model: &str, word: &str) -> Result<Reasoning, String> {
    if word == LEVEL_OFF {
        return Ok(Reasoning::Off);
    }
    parse_effort(word).map(Reasoning::Effort).ok_or_else(|| {
        format!(
            "Invalid reasoning level '{word}' in model specification \
             '{provider}/{model}#{word}'. Expected '{LEVEL_OFF}' (reasoning off) or one of: {}",
            EFFORT_WORDS.map(|effort| effort.as_str()).join(", ")
        )
    })
}

/// The refusal of every level word on a model that cannot disable reasoning.
fn cannot_disable_message(model: &str) -> String {
    format!(
        "Model '{model}' cannot disable reasoning: its catalog row does not list the level \
         '{LEVEL_OFF}'"
    )
}

/// What rig's catalog row takes, as an error message names it.
fn rig_row_takes(support: &ReasoningSupport) -> String {
    match support.levels() {
        Some(levels) if !levels.is_empty() => format!(
            "lists {}",
            levels
                .iter()
                .map(|effort| effort.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ),
        _ if support.budget().is_some() => {
            "takes a reasoning budget, not an effort level".to_string()
        }
        _ => "takes no effort level".to_string(),
    }
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/config/resolver.rs"]
mod resolver_test;

#[cfg(test)]
#[path = "../../test/config/cache_section.rs"]
mod cache_section_test;

// endregion: --- Tests
