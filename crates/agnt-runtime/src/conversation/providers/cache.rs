//! The cached provider client: the concrete client a provider string binds,
//! and the key that tells two configurations apart.

use crate::config::models_cache::ModelCost;
use crate::config::pricing::PricingView;

use super::facts::bind_and_erase;

pub enum CachedProviderClient {
    /// GitHub Copilot is an OpenAI-shaped provider in rig 0.45, so it holds the
    /// same client type as [`Self::OpenAi`], connected on the Copilot dialect.
    Copilot(rig::providers::openai::OpenAI),
    OpenAi(rig::providers::openai::OpenAI),
    /// OpenAI-compatible providers that use `/chat/completions` instead of `/responses`.
    /// Automatically selected when `base_url` is set for the `openai` provider.
    /// In rig 0.43 the route lives in the client's `OpenAIConfig` (`Route::Chat`),
    /// so this variant holds the same client type as [`Self::OpenAi`].
    OpenAiCompletions(rig::providers::openai::OpenAI),
    Anthropic(rig::providers::anthropic::Anthropic),
    Ollama(rig::providers::ollama::Ollama),
    Mock(rig::test_utils::MockCompletionModel),
}

impl CachedProviderClient {
    /// Erase the cached provider's completion model into a `DynModel<Completion>`.
    ///
    /// The erased model runs the same driver as the concrete model it was made
    /// from, so a consumer that only sends completion requests does not name the
    /// provider's wire or transport. Each provider's `completion()` returns a
    /// different concrete `Model<W>`, so the match arms erase to the one shared
    /// `DynModel<Completion>` type.
    ///
    /// `pricing` is the ladder over the models cache, `cache_section` the
    /// cache section the model's block resolves to (its declared `catalog`,
    /// else its name), and `config_pricing` the user's price for the model.
    /// When either price source is given, the wire is bound to the model's
    /// resolved spec, so `DynModel::spec()` answers with the ladder's prices
    /// instead of the built-in catalog's. With neither, the wire keeps the
    /// built-in catalog's answer.
    ///
    /// The pair is the erased model and the name its wire reports: the vendor
    /// rig files the model's facts and spec under. `None` only for the mock
    /// variant, whose wire names no vendor.
    pub fn build_dyn_model(
        &self,
        model_name: &str,
        cache_section: &str,
        pricing: Option<&PricingView<'_>>,
        config_pricing: Option<&ModelCost>,
    ) -> Result<
        (rig::DynModel<rig::operation::Completion>, Option<String>),
        nu_protocol::LabeledError,
    > {
        log::debug!("build_dyn_model: model={model_name}");
        let bound = match self {
            CachedProviderClient::Copilot(c) => bind_and_erase(
                c.completion(model_name),
                model_name,
                cache_section,
                pricing,
                config_pricing,
            ),
            CachedProviderClient::OpenAi(c) => bind_and_erase(
                c.completion(model_name),
                model_name,
                cache_section,
                pricing,
                config_pricing,
            ),
            CachedProviderClient::OpenAiCompletions(c) => bind_and_erase(
                c.completion(model_name),
                model_name,
                cache_section,
                pricing,
                config_pricing,
            ),
            CachedProviderClient::Anthropic(c) => bind_and_erase(
                c.completion(model_name),
                model_name,
                cache_section,
                pricing,
                config_pricing,
            ),
            CachedProviderClient::Ollama(c) => bind_and_erase(
                c.completion(model_name),
                model_name,
                cache_section,
                pricing,
                config_pricing,
            ),
            // The mock wire names no vendor, and tests price it with
            // `priced_as`, so it takes no bound facts.
            CachedProviderClient::Mock(m) => (m.clone().erase(), None),
        };
        Ok(bound)
    }
}

pub type ClientCacheKey = (String, Option<String>, Option<String>, Option<u64>);
