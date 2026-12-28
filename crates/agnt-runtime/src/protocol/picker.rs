use rig::completion::Reasoning;

use agnt_kernel::ActiveModel;

use crate::config::PluginConfig;
use crate::config::models_cache::{ModelCost, ModelsCache};
use crate::config::pricing::{PricingView, ResolvedPricing};
use crate::protocol::persona::PersonaSummary;

// region:    --- Types

#[derive(Debug, Clone, PartialEq)]
pub struct ModelPickerOption {
    pub provider: String,
    pub model: String,
    pub identity: String,
    pub display: String,
    pub active: bool,
    pub context_window: Option<u32>,
    pub max_output: Option<u32>,
    /// The model's price, or `None` when nothing prices it. The rates are raw:
    /// the drawer derives the money text of its cell from them.
    pub cost: Option<ModelPrice>,
    pub configured: bool,
    pub provider_display_name: String,
    /// The reasoning levels the cache row lists, in catalog order; empty when
    /// the row lists none. `none` is a level like the others: it selects
    /// reasoning off.
    pub levels: Vec<String>,
}

/// One model's price, as the picker carries it: the raw rates the ladder
/// resolved, in USD, with no rounding and no glyphs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelPrice {
    /// The uncached input rate.
    pub input: f64,
    /// The output rate, reasoning included.
    pub output: f64,
    /// The token count both rates are quoted per.
    pub unit: PriceUnit,
}

/// The token count a price's rates are quoted per.
///
/// rig's catalog, models.dev, and a per-model `pricing` block all quote USD per
/// million tokens, so that is the one unit a price arrives in. The variant
/// records the fact, and the drawer reads it rather than assuming it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceUnit {
    /// US dollars per million tokens.
    PerMillionTokens,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentPickerOption {
    pub name: String,
    pub description: Option<String>,
    pub display: String,
    pub builtin: bool,
}

// endregion: --- Types

// region:    --- Functions

/// Format a model identity with the reasoning its spec selected.
///
/// The bare `provider/model` when no reasoning is selected, else
/// `provider/model#<word>` — the shape [`PluginConfig::resolve_model`] parses
/// back. Reasoning off is the word `none`. A model that already carries the
/// provider prefix keeps it.
///
/// [`PluginConfig::resolve_model`]: crate::config::PluginConfig::resolve_model
pub fn format_model_identity(provider: &str, model: &str, reasoning: Option<&Reasoning>) -> String {
    let identity = if model.starts_with(&format!("{provider}/")) {
        model.to_string()
    } else {
        format!("{provider}/{model}")
    };
    match reasoning {
        Some(Reasoning::Effort(effort)) => format!("{identity}#{}", effort.as_str()),
        Some(Reasoning::Off) => format!("{identity}#none"),
        // No suffix for no reasoning, and none for a budget: a token count is
        // not a spec word.
        _ => identity,
    }
}

// endregion: --- Functions

// region:    --- PluginConfig

impl PluginConfig {
    /// The model picker catalog: every model this configuration can serve.
    ///
    /// The catalog comes from two facts the configuration already holds — its
    /// provider blocks and its models cache — so a caller needs no second copy
    /// of the cache.
    pub fn model_picker_catalog(&self, active_model: &ActiveModel) -> Vec<ModelPickerOption> {
        self.model_picker_catalog_with(active_model, self.models_cache.as_ref())
    }

    /// The same catalog derived over `cache` in place of the configuration's
    /// own snapshot.
    ///
    /// A caller that has just read a fresher models.dev cache names it here,
    /// so the provider blocks stay the ones this configuration holds while the
    /// metadata comes from the file.
    pub(crate) fn model_picker_catalog_with(
        &self,
        active_model: &ActiveModel,
        cache: Option<&ModelsCache>,
    ) -> Vec<ModelPickerOption> {
        let mut options: Vec<ModelPickerOption> = Vec::new();
        // The cost column reads the pricing ladder, so a model the session prices
        // by a configured price or by its own catalog row shows that price here
        // too.
        let pricing = cache.map(PricingView::new);
        let cost_of = |provider_id: &str, model_id: &str, config_pricing: Option<&ModelCost>| {
            let resolved = match pricing.as_ref() {
                Some(view) => view.pricing_for(provider_id, model_id, config_pricing),
                None => ResolvedPricing::from_config(config_pricing),
            };
            resolved.pricing.map(|price| ModelPrice {
                input: price.input,
                output: price.output,
                unit: PriceUnit::PerMillionTokens,
            })
        };

        // Only show models from providers that have a provider block in config.toml.
        // A block whose resolved cache section exists is a full-catalog endpoint,
        // so every section row is runnable through it. A block with no section
        // serves only what it declares. The cache section supplies metadata either
        // way, joined by model id.
        for (provider_id, provider_cfg) in &self.providers {
            let section = self.cache_section(provider_id);
            let provider_spec = cache.and_then(|cache| cache.provider_spec(section));
            let section_models = provider_spec.map(|spec| &spec.models);

            let mut model_ids: Vec<&str> = section_models
                .map(|models| models.keys().map(String::as_str).collect())
                .unwrap_or_default();
            for model_id in provider_cfg.models.keys() {
                if !model_ids.contains(&model_id.as_str()) {
                    model_ids.push(model_id.as_str());
                }
            }

            for model_id in model_ids {
                let identity = format!("{provider_id}/{model_id}");
                let model_spec = provider_spec.and_then(|spec| spec.models.get(model_id));
                let model_name = model_spec
                    .map(|spec| spec.name.as_str())
                    .unwrap_or(model_id);
                let model_cfg = provider_cfg.models.get(model_id);
                options.push(ModelPickerOption {
                    provider: provider_id.clone(),
                    model: model_id.to_string(),
                    identity: identity.clone(),
                    display: format!("{provider_id} / {model_name}"),
                    active: identity == active_model.model,
                    context_window: model_spec.map(|spec| spec.limit.context),
                    max_output: model_spec.map(|spec| spec.limit.output),
                    cost: cost_of(
                        section,
                        model_id,
                        model_cfg.and_then(|cfg| cfg.pricing.as_ref()),
                    ),
                    configured: model_cfg.is_some(),
                    provider_display_name: provider_id.clone(),
                    levels: model_spec
                        .map(|spec| spec.reasoning_options.clone())
                        .unwrap_or_default(),
                });
            }
        }

        // Sort: by provider, then configured first, then alphabetical
        options.sort_by(|a, b| {
            a.provider
                .to_ascii_lowercase()
                .cmp(&b.provider.to_ascii_lowercase())
                .then_with(|| b.configured.cmp(&a.configured))
                .then_with(|| {
                    a.model
                        .to_ascii_lowercase()
                        .cmp(&b.model.to_ascii_lowercase())
                })
        });

        options
    }
}

// endregion: --- PluginConfig

// region:    --- Froms

impl From<&PersonaSummary> for AgentPickerOption {
    fn from(agent: &PersonaSummary) -> Self {
        let display = if agent.builtin {
            match &agent.description {
                Some(desc) => format!("{} — {} [built-in]", agent.name, desc),
                None => format!("{} [built-in]", agent.name),
            }
        } else {
            match &agent.description {
                Some(desc) => format!("{} — {}", agent.name, desc),
                None => agent.name.clone(),
            }
        };
        Self {
            name: agent.name.clone(),
            description: agent.description.clone(),
            display,
            builtin: agent.builtin,
        }
    }
}

// endregion: --- Froms

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/protocol/picker.rs"]
mod picker_test;

#[cfg(test)]
#[path = "../../test/protocol/picker/levels.rs"]
mod levels_test;

#[cfg(test)]
#[path = "../../test/protocol/picker/list_models.rs"]
mod list_models_test;

// endregion: --- Tests
