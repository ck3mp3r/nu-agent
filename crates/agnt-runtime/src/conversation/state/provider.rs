use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use super::super::managers::ProviderManager;
use super::super::providers::{
    CachedProviderClient, ClientCacheKey, build_anthropic_client, build_copilot_client,
    build_ollama_client, build_openai_client,
};
use crate::config::models_cache::{ModelCost, ModelsCache};
use crate::config::pricing::PricingView;
use crate::config::{Config, ModelRoleConfig, PluginConfig};
use crate::conversation::providers::clients::build_http_client;
use crate::error::RuntimeError;
use crate::protocol::picker::format_model_identity;

pub struct ProviderState {
    config: Config,
    startup_plugin_config: Option<PluginConfig>,
    /// The resolved Copilot credential directory; `None` falls back to the
    /// platform default.
    copilot_token_dir: Option<std::path::PathBuf>,
    cached_client: Option<CachedProviderClient>,
    cached_client_key: Option<ClientCacheKey>,
    /// The vendor the cached client's wire reports: the name rig files the
    /// model's facts and spec under. `None` before a build, when the client was
    /// invalidated, and for a wire that names no vendor (the mock).
    wire_vendor: Option<String>,
}

impl ProviderState {
    pub fn new(config: Config, startup_plugin_config: Option<PluginConfig>) -> Self {
        Self {
            config,
            startup_plugin_config,
            copilot_token_dir: None,
            cached_client: None,
            cached_client_key: None,
            wire_vendor: None,
        }
    }

    /// Inject the resolved Copilot credential directory
    /// ([`Paths::copilot_token_dir`](crate::config::Paths::copilot_token_dir)).
    pub fn with_copilot_token_dir(mut self, dir: impl Into<std::path::PathBuf>) -> Self {
        self.copilot_token_dir = Some(dir.into());
        self
    }

    /// Construct a provider state with a pre-built client.
    ///
    /// The client is cached under the config's cache key, so
    /// [`Self::ensure_client_cached`] is a no-op and [`Self::build_dyn_model`]
    /// builds from the injected client instead of a transport client. Use this
    /// to drive the runtime with a substitute client (for example a mock model)
    /// without building a real HTTP transport.
    pub fn with_client(config: Config, client: CachedProviderClient) -> Self {
        let mut state = Self::new(config, None);
        state.cached_client_key = Some(state.cache_key());
        state.cached_client = Some(client);
        state
    }

    /// Carry the startup plugin configuration
    /// [`AgentRuntime::load_plugins`](crate::conversation::runtime::AgentRuntime::load_plugins)
    /// reads.
    ///
    /// This writes that one cell. The cached client and its key stay as
    /// [`Self::with_client`] set them, so the client still serves the turns and
    /// the plugin host still loads from the configuration.
    pub fn with_startup_plugin_config(mut self, config: PluginConfig) -> Self {
        self.startup_plugin_config = Some(config);
        self
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn cache_key(&self) -> ClientCacheKey {
        (
            self.config.provider.clone(),
            self.config.api_key.clone(),
            self.config.base_url.clone(),
            self.config.read_timeout_secs,
        )
    }

    pub async fn ensure_client_cached(&mut self) -> Result<(), RuntimeError> {
        let key = self.cache_key();
        if self.cached_client_key.as_ref() == Some(&key) {
            return Ok(());
        }
        let provider_key = self.config.provider.as_str();
        let provider_type = self.config.provider_kind.as_deref().unwrap_or(provider_key);
        log::info!(
            "creating {} client (type={}) for model={}",
            provider_key,
            provider_type,
            self.config.model
        );
        let client = match provider_type {
            "copilot" | "github-copilot" | "github_copilot" => CachedProviderClient::Copilot(
                build_copilot_client(
                    &self.config,
                    &crate::utils::env_map::process_env(),
                    self.copilot_token_dir.as_deref(),
                    rig::http_client::ReqwestClient::from(build_http_client(
                        self.config.read_timeout_secs,
                    )?),
                )
                .await?,
            ),
            "openai" => CachedProviderClient::OpenAi(build_openai_client(&self.config)?),
            "anthropic" => CachedProviderClient::Anthropic(build_anthropic_client(&self.config)?),
            "ollama" => CachedProviderClient::Ollama(build_ollama_client(&self.config)?),
            other => {
                return Err(RuntimeError::Labeled {
                    message: format!(
                        "Unsupported provider: '{other}' (from config key '{provider_key}')"
                    ),
                    label: None,
                    help: Some(
                        "Supported: copilot, openai, anthropic, ollama. Set 'provider' field in provider config to map custom names."
                            .to_string(),
                    ),
                });
            }
        };
        self.cached_client = Some(client);
        self.cached_client_key = Some(key);
        // The new client has not built a wire yet: the vendor its wire reports
        // is unknown until the next build.
        self.set_wire_vendor(None);
        Ok(())
    }

    pub fn invalidate_cache(&mut self) {
        self.cached_client = None;
        self.cached_client_key = None;
        self.set_wire_vendor(None);
    }

    /// The vendor the built wire reports, `None` before a build.
    ///
    /// This is the name rig files the model's facts and spec under, so a
    /// consumer that resolves a spec takes it before the config's own spelling.
    /// Crate-only: the runtime is the one reader, and
    /// [`ProviderManager::wire_vendor`](crate::conversation::managers::ProviderManager::wire_vendor)
    /// is the seam it reads through.
    pub(crate) fn wire_vendor(&self) -> Option<&str> {
        self.wire_vendor.as_deref()
    }

    /// Record the vendor the wire a build landed on reports.
    fn set_wire_vendor(&mut self, vendor: Option<String>) {
        self.wire_vendor = vendor;
    }

    pub fn startup_plugin_config(&self) -> Option<&PluginConfig> {
        self.startup_plugin_config.as_ref()
    }

    pub fn switch_model(&mut self, model_spec: &str) -> Result<String, String> {
        let plugin_config = self.startup_plugin_config.clone().ok_or_else(|| {
            "model switch unavailable: startup plugin config cache is missing".to_string()
        })?;
        let role_config = ModelRoleConfig {
            model: model_spec.to_string(),
            ..Default::default()
        };
        let mut resolved = plugin_config.resolve_model(&role_config)?;
        // The whole config is replaced, and `resolve_model` owns no preamble:
        // re-derive it for the new provider/model the way startup
        // (`resolve_role_config`) and the persona override do, so the switch
        // never strips the preamble part of the system prompt.
        resolved.preamble =
            crate::config::resolve_preamble(&plugin_config, &resolved.provider, &resolved.model);
        self.config = resolved;
        self.invalidate_cache();
        Ok(format_model_identity(
            &self.config.provider,
            &self.config.model,
            self.config.reasoning.as_ref(),
        ))
    }

    /// Canonical constructor for the erased completion model.
    ///
    /// Ensures the client is cached for the current config, then erases the
    /// completion model into a `DynModel<Completion>` built from the **bare**
    /// model name (`self.config.model`). Both startup and model switching route
    /// through it so the bare-name extraction lives in exactly one place.
    ///
    /// The model is bound to the pricing ladder over the startup models cache,
    /// so `DynModel::spec()` answers with the ladder's prices. Without a cache
    /// the configured price still applies; with neither, the wire keeps the
    /// built-in catalog's answer.
    ///
    /// Answers the model and the vendor its wire reports, and keeps that vendor
    /// (`Self::wire_vendor`) for the spec resolutions that follow the build.
    pub async fn build_dyn_model(
        &mut self,
    ) -> Result<(rig::DynModel<rig::operation::Completion>, Option<String>), RuntimeError> {
        self.ensure_client_cached().await?;
        let client = self.cached_client.as_ref().ok_or_else(|| {
            RuntimeError::Custom("client must be cached after ensure_client_cached".to_string())
        })?;
        let (pricing, config_pricing) = self.model_pricing();
        let (model, wire_vendor) = client.build_dyn_model(
            &self.config.model,
            self.config.cache_section(),
            pricing.as_ref(),
            config_pricing,
        )?;
        self.set_wire_vendor(wire_vendor.clone());
        Ok((model, wire_vendor))
    }

    /// The price ladder over the startup models cache and the configured price
    /// for the active model: what a wire is bound to when it is built.
    fn model_pricing(&self) -> (Option<PricingView<'_>>, Option<&ModelCost>) {
        let cache = self
            .startup_plugin_config
            .as_ref()
            .and_then(|config| config.models_cache.as_ref());
        (cache.map(PricingView::new), self.config.pricing.as_ref())
    }
}

// region:    --- ModelSlot

/// The erased completion model, and whether it still matches the active config.
///
/// The runtime and the compactor share one slot: every turn's agent is built
/// from it, and the compactor summarizes with it. A model switch only marks the
/// slot stale ([`Self::mark_pending`]); the provider client and the model erased
/// from it build at the slot's next use ([`Self::ensure`]), never inside the
/// switch. A switch therefore awaits no transport: a provider whose client takes
/// seconds to answer, or never answers, cannot wedge the surface.
///
/// Three states, one owner, two consumers (the turn executor and the compactor):
///
/// - *built*: the slot holds the model the active config names.
/// - *pending*: a switch left it stale, or nothing has built it yet, so its
///   next use builds.
/// - *building*: a consumer owns the build, and the slot is being written.
///
/// A slot can start pending ([`Self::pending`]): a composition root then pays
/// no provider client and no transport on the startup path. The never-built
/// state is the pending state and the cell holds no model, so the reader
/// contract below is the whole of it — a reader that cannot be served yields.
/// Only [`Self::install`] fills the cell, and it clears the staleness in the
/// same write, so a slot that serves a reader always holds the model the active
/// config names.
///
/// The build is the only slow step and only one consumer may own it, so a
/// second consumer that finds the slot pending or building YIELDS
/// (`Self::try_built` answers `None`) instead of waiting: a slow or wedged
/// build then holds nobody but the consumer that started it.
#[derive(Clone)]
pub struct ModelSlot {
    cell: Arc<Mutex<Option<rig::DynModel<rig::operation::Completion>>>>,
    pending: Arc<AtomicBool>,
    building: Arc<AtomicBool>,
}

impl ModelSlot {
    /// A slot holding a built model, with nothing pending and nothing building.
    pub fn from_model(model: rig::DynModel<rig::operation::Completion>) -> Self {
        Self {
            cell: Arc::new(Mutex::new(Some(model))),
            pending: Arc::new(AtomicBool::new(false)),
            building: Arc::new(AtomicBool::new(false)),
        }
    }

    /// A slot nothing has built into yet.
    ///
    /// The cell holds no model, so a composition root builds no model and
    /// creates no provider client on the startup path. The slot starts stale:
    /// its first use builds and installs ([`Self::ensure`]), and every reader
    /// that cannot be served yields — [`Self::try_built`] answers `None` —
    /// instead of being handed an empty cell. The emptiness is the pending
    /// state, so the first [`Self::install`] fills the cell and clears the
    /// staleness in one write.
    pub(crate) fn pending() -> Self {
        Self {
            cell: Arc::new(Mutex::new(None)),
            pending: Arc::new(AtomicBool::new(true)),
            building: Arc::new(AtomicBool::new(false)),
        }
    }

    /// The model the slot holds now, cloned: `None` for a slot nothing has
    /// built into yet.
    ///
    /// After [`Self::mark_pending`] this is the model in use before the switch:
    /// an in-flight turn keeps it, and a reader that asks before the next use
    /// sees the previous identity. A switch keeps the superseded model rather
    /// than clearing, so its readers are never served an empty cell; the only
    /// empty cell is the one [`Self::pending`] started, whose readers yield.
    pub fn model(&self) -> Option<rig::DynModel<rig::operation::Completion>> {
        self.lock().clone()
    }

    /// The shared model cell, for a consumer that holds the raw handle (the
    /// compactor). Its value is `None` until the slot's first build.
    pub fn cell(&self) -> Arc<Mutex<Option<rig::DynModel<rig::operation::Completion>>>> {
        Arc::clone(&self.cell)
    }

    /// Whether a switch left the slot stale, so its next use must build.
    pub fn is_pending(&self) -> bool {
        self.pending.load(Ordering::SeqCst)
    }

    /// Whether a consumer is building the slot right now.
    fn is_building(&self) -> bool {
        self.building.load(Ordering::SeqCst)
    }

    /// Record that the config no longer matches the model in the slot.
    ///
    /// This is a switch's only model write: no client is created and nothing is
    /// awaited.
    pub fn mark_pending(&self) {
        self.pending.store(true, Ordering::SeqCst);
    }

    /// Record that this consumer owns the build.
    ///
    /// A second consumer reads the slot through [`Self::try_built`] and yields
    /// on it, so the build has one owner and no reader waits for it.
    pub(crate) fn mark_building(&self) {
        self.building.store(true, Ordering::SeqCst);
    }

    /// The model the slot holds when it is built and fresh.
    ///
    /// `None` while a switch left the slot stale, nothing has built it yet, or
    /// a consumer is building it: a reader that cannot be served yields rather
    /// than waits, so a slow or wedged build holds only the consumer that
    /// started it.
    pub(crate) fn try_built(&self) -> Option<rig::DynModel<rig::operation::Completion>> {
        (!self.is_pending() && !self.is_building())
            .then(|| self.model())
            .flatten()
    }

    /// Install `model` and clear the staleness the build answered.
    ///
    /// The install is the build's own write, so it fills the cell and releases
    /// the ownership too. It is the only write that puts a model in a slot that
    /// started empty.
    pub fn install(&self, model: rig::DynModel<rig::operation::Completion>) {
        *self.lock() = Some(model);
        self.pending.store(false, Ordering::SeqCst);
        self.building.store(false, Ordering::SeqCst);
    }

    /// The model the active config names, built when the slot is stale.
    ///
    /// `build` is the provider's own construction ([`ProviderState::build_dyn_model`]),
    /// so the provider client is created here, at first use. This is the
    /// awaiting form: the build belongs to the caller that asked for it. A
    /// failed build releases the ownership and leaves the slot stale, so the
    /// next use tries again.
    pub async fn ensure<F, Fut>(
        &self,
        build: F,
    ) -> Result<rig::DynModel<rig::operation::Completion>, RuntimeError>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<
                Output = Result<rig::DynModel<rig::operation::Completion>, RuntimeError>,
            >,
    {
        if !self.is_pending()
            && let Some(model) = self.model()
        {
            return Ok(model);
        }
        self.mark_building();
        let model = match build().await {
            Ok(model) => model,
            Err(e) => {
                self.release_building();
                return Err(e);
            }
        };
        self.install(model.clone());
        Ok(model)
    }

    /// Give the build ownership back after a build that landed no model.
    fn release_building(&self) {
        self.building.store(false, Ordering::SeqCst);
    }

    /// The shared cell, recovered if a switch panicked mid-write.
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<rig::DynModel<rig::operation::Completion>>> {
        self.cell.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

// endregion: --- ModelSlot

impl ProviderManager for ProviderState {
    fn provider_config(&self) -> &Config {
        &self.config
    }

    fn provider_config_mut(&mut self) -> &mut Config {
        &mut self.config
    }

    async fn ensure_client_cached(&mut self) -> Result<(), RuntimeError> {
        self.ensure_client_cached().await
    }

    fn invalidate_cache(&mut self) {
        self.invalidate_cache()
    }

    fn switch_model(&mut self, model_spec: &str) -> Result<String, String> {
        self.switch_model(model_spec)
    }

    async fn build_dyn_model(
        &mut self,
    ) -> Result<rig::DynModel<rig::operation::Completion>, RuntimeError> {
        ProviderState::build_dyn_model(self)
            .await
            .map(|(model, _wire_vendor)| model)
    }

    fn wire_vendor(&self) -> Option<&str> {
        ProviderState::wire_vendor(self)
    }

    fn startup_plugin_config(&self) -> Option<&PluginConfig> {
        self.startup_plugin_config.as_ref()
    }

    /// Install `cache` into the startup snapshot, so the next switch resolves
    /// and the next model build prices against the rows it carries.
    ///
    /// Nothing is installed when no startup snapshot is held. The cached client
    /// is dropped when the cache value changed, so the build that follows binds
    /// the ladder over the new rows.
    fn set_startup_models_cache(&mut self, cache: Option<ModelsCache>) {
        let Some(config) = &mut self.startup_plugin_config else {
            return;
        };
        if config.models_cache == cache {
            return;
        }
        config.models_cache = cache;
        self.invalidate_cache();
    }
}

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/conversation/state/provider.rs"]
mod provider_test;

// endregion: --- Tests
