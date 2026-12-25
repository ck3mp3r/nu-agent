//! Shared fixtures for the switch tests.
//!
//! These build a provider state that can actually switch models, which means a
//! startup plugin config. The resolved provider is a name the models cache
//! lists, so a switch changes the config without reaching a transport: the model
//! builds at its next use, and only the test that drives that build constructs a
//! client.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use rig::DynModel;
use rig::operation::Completion;
use rig::test_utils::MockCompletionModel;

use super::harness::*;
use super::*;
use crate::config::models_cache::{ModelLimit, ModelSpec, ProviderSpec};
use crate::config::{Config, PluginConfig};
use crate::conversation::managers::ProviderManager;
use crate::conversation::state::provider::ProviderState;
use crate::error::RuntimeError;
use crate::types::Message;

/// One cache row for `model` with `context` as its context limit and, when the
/// row lists one, `input` as its input limit.
pub(super) fn cache_row(model: &str, context: u32, input: Option<u32>) -> (String, ModelSpec) {
    (
        model.to_string(),
        ModelSpec {
            id: model.to_string(),
            name: model.to_string(),
            tool_call: true,
            limit: ModelLimit {
                context,
                output: 500,
                input,
            },
            cost: None,
            modalities: None,
            reasoning_options: Vec::new(),
        },
    )
}

/// A cache listing two `ollama` rows with different context limits, so a
/// switch between them changes the active model's context window.
pub(super) fn two_limit_cache() -> crate::config::ModelsCache {
    crate::config::ModelsCache {
        providers: HashMap::from([(
            "ollama".to_string(),
            ProviderSpec {
                id: "ollama".to_string(),
                name: "ollama".to_string(),
                env: Vec::new(),
                api: None,
                models: HashMap::from([
                    cache_row("small", 1_000, None),
                    cache_row("large", 2_000, None),
                ]),
            },
        )]),
    }
}

/// The startup plugin config that carries [`two_limit_cache`].
pub(super) fn two_limit_plugin_config() -> PluginConfig {
    PluginConfig {
        models_cache: Some(two_limit_cache()),
        ..PluginConfig::default()
    }
}

/// A runtime whose provider resolves model limits from [`two_limit_cache`].
///
/// The provider carries the startup plugin config, so `ModelSwitching`'s
/// `switch_model` resolves and applies a new model. The provider has no cached
/// client: a switch leaves the model stale, and only a test that drives the
/// model's next use asks for a client.
pub(super) fn fixture_with_two_limits() -> Result<RuntimeFixture> {
    let mut fixture = make_runtime(text_model("unused"))?;
    fixture.runtime.provider =
        ProviderState::new(runtime_config(), Some(two_limit_plugin_config()));
    Ok(fixture)
}

/// Record `consumed` tokens as the meter's last reported context count.
///
/// The switch gate counts the session's next request from its store, never this
/// count: a test that records a count records the input the gate SHALL ignore.
/// A `None` count records nothing.
pub(super) fn set_consumed(fixture: &RuntimeFixture, consumed: Option<u64>) {
    if let Some(consumed) = consumed {
        fixture
            .runtime
            .meter
            .record_usage(rig::completion::Usage::new().input_tokens(consumed));
    }
}

/// Seed `session_id`'s conversation with one user message of `chars`
/// characters, and answer the messages the store now holds.
///
/// A session's real next-request size is its stored conversation: the switch
/// gate counts exactly what the compaction decision counts. The estimator
/// counts about two tokens for every seven characters, so `chars` is what a
/// test scales the count with.
pub(super) async fn seed_session(
    memory: &crate::session::CachedMemory,
    session_id: &str,
    chars: usize,
) -> Result<Vec<Message>> {
    let store = memory
        .rig_store(session_id)
        .await
        .map_err(|e| format!("rig store should open: {e:?}"))?;
    let mut conversation = rig_memory::load(&*store, session_id)?;
    conversation.extend([Message::user("q".repeat(chars))]);
    rig_memory::save(&*store, session_id, &mut conversation)?;
    stored_messages(memory, session_id).await
}

/// The messages `session_id`'s store holds now.
pub(super) async fn stored_messages(
    memory: &crate::session::CachedMemory,
    session_id: &str,
) -> Result<Vec<Message>> {
    let store = memory
        .rig_store(session_id)
        .await
        .map_err(|e| format!("rig store should open: {e:?}"))?;
    let conversation = rig_memory::load(&*store, session_id)?;
    Ok(conversation
        .messages()
        .iter()
        .map(|message| (**message).clone())
        .collect())
}

/// The tokens the compaction decision counts for `messages` with no meter
/// anchor: the estimator over the whole conversation.
pub(super) fn request_tokens_of(messages: &[Message]) -> u64 {
    rig_memory::request_tokens((None, None), messages, None)
}

/// A provider that answers every model build with a mock, and caches nothing.
///
/// A switch marks the shared model stale, so the first post-switch turn pays the
/// build. The real provider would construct a transport client there; this one
/// answers the mock the test already drives, so a post-switch turn runs with no
/// HTTP client, no keychain and no TLS provider.
pub(super) struct MockBuildProvider {
    inner: ProviderState,
    model: MockCompletionModel,
}

impl MockBuildProvider {
    /// A provider whose build answers `model`, over the two-limit cache so a
    /// switch resolves a smaller window.
    pub(super) fn new(model: MockCompletionModel) -> Self {
        Self {
            inner: ProviderState::new(runtime_config(), Some(two_limit_plugin_config())),
            model,
        }
    }
}

impl ProviderManager for MockBuildProvider {
    fn provider_config(&self) -> &Config {
        self.inner.provider_config()
    }

    fn provider_config_mut(&mut self) -> &mut Config {
        self.inner.provider_config_mut()
    }

    async fn ensure_client_cached(&mut self) -> core::result::Result<(), RuntimeError> {
        Ok(())
    }

    fn invalidate_cache(&mut self) {
        self.inner.invalidate_cache()
    }

    fn switch_model(&mut self, model_spec: &str) -> core::result::Result<String, String> {
        self.inner.switch_model(model_spec)
    }

    async fn build_dyn_model(
        &mut self,
    ) -> core::result::Result<DynModel<Completion>, RuntimeError> {
        Ok(self.model.clone().erase())
    }

    fn startup_plugin_config(&self) -> Option<&PluginConfig> {
        self.inner.startup_plugin_config()
    }

    fn wire_vendor(&self) -> Option<&str> {
        self.inner.wire_vendor()
    }
}

/// A provider that counts every model build and answers it the real way.
///
/// The counter is the observable the switch tests pin: a switch constructs no
/// provider client, so the counter stays 0, and the model's next use pays the
/// build. The inner provider answers the build itself, so a test keeps the model
/// and the wire a real build produces.
pub(super) struct BuildCountingProvider {
    inner: ProviderState,
    builds: Arc<AtomicUsize>,
}

impl BuildCountingProvider {
    /// A counting provider over `inner`.
    pub(super) fn new(inner: ProviderState) -> Self {
        Self {
            inner,
            builds: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// The build counter, shared with the fixture that drives this provider.
    pub(super) fn builds(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.builds)
    }
}

impl ProviderManager for BuildCountingProvider {
    fn provider_config(&self) -> &Config {
        self.inner.provider_config()
    }

    fn provider_config_mut(&mut self) -> &mut Config {
        self.inner.provider_config_mut()
    }

    async fn ensure_client_cached(&mut self) -> core::result::Result<(), RuntimeError> {
        self.inner.ensure_client_cached().await
    }

    fn invalidate_cache(&mut self) {
        self.inner.invalidate_cache()
    }

    fn switch_model(&mut self, model_spec: &str) -> core::result::Result<String, String> {
        self.inner.switch_model(model_spec)
    }

    async fn build_dyn_model(
        &mut self,
    ) -> core::result::Result<DynModel<Completion>, RuntimeError> {
        self.builds.fetch_add(1, Ordering::SeqCst);
        ProviderManager::build_dyn_model(&mut self.inner).await
    }

    fn startup_plugin_config(&self) -> Option<&PluginConfig> {
        self.inner.startup_plugin_config()
    }

    fn wire_vendor(&self) -> Option<&str> {
        self.inner.wire_vendor()
    }
}
