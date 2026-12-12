//! The compaction planning spec a resolved config resolves.
//!
//! The spec is filed under the vendor the wire reports, sized from the config's
//! own window and output limits, and metered against the input limit its catalog
//! row or its models-cache row lists. Each fact derives from fields [`Config`]
//! owns, so the behavior lives on the owner and a caller cannot read them apart
//! from the rule that combines them.

// region:    --- Modules

use crate::config::{Config, ModelsCache, defaults};

use rig::catalog::{Catalog, ModelSpec};
use rig::providers::registry::{Format, ProviderId};

use super::compactor::{normalize_vendor, resolve_model_spec};

// endregion: --- Modules

// region:    --- Config

impl Config {
    /// The vendor a spec resolution falls back on: the config's declared rig
    /// impl, else its provider key, normalized to the name rig registers.
    ///
    /// A built model answers through `wire_vendor`, so this covers the window
    /// before that build and nothing else. It exists because the Copilot client
    /// accepts `copilot`, `github-copilot` and `github_copilot`
    /// ([`ProviderState::ensure_client_cached`](crate::conversation::state::provider::ProviderState::ensure_client_cached))
    /// while rig registers only the first.
    ///
    /// A rig rename of the Copilot dialect fails the fallback's pin
    /// (`test/conversation/compaction/compactor/vendor.rs`, which compares this
    /// resolution against the wire's own name) instead of disabling compaction
    /// silently. That pin is why this table cannot rot the way a parallel
    /// per-provider name table would: the wire stays the authority
    /// (`CachedProviderClient::bind_and_erase`), and this only covers the moment
    /// before the wire has spoken.
    pub(crate) fn rig_vendor_fallback(&self) -> &str {
        normalize_vendor(self.provider_kind.as_deref().unwrap_or(&self.provider))
    }

    /// The most input tokens one request may send to `vendor`'s model, from the
    /// row that lists it.
    ///
    /// A model rig's built-in catalog files keeps the catalog's fact: the cache
    /// row is not consulted for it, so an upstream `max_input_tokens` (or its
    /// absence) stands. Any other model reads `limit.input` from `cache`'s row
    /// for this config's own cache section, `None` when the row does not list it
    /// or no cache is given.
    pub(crate) fn input_limit(&self, vendor: &str, cache: Option<&ModelsCache>) -> Option<u32> {
        let id = ProviderId::new(vendor, Format::OpenAi).or_else(|| ProviderId::catalog(vendor))?;
        if let Some(builtin) = Catalog::builtin().get(id, &self.model) {
            return builtin.spec.max_input_tokens;
        }
        cache?
            .get_spec(self.cache_section(), &self.model)?
            .limit
            .input
    }

    /// The `ModelSpec` this config's compaction policy plans against.
    ///
    /// It names the provider the spec must be filed under — `wire_vendor` first,
    /// the config's own spelling only as the fallback
    /// [`Self::rig_vendor_fallback`] defines — and sizes the window from the
    /// config's own limits, so a call site cannot forget the naming rule. The
    /// input limit comes from `cache`, through [`Self::input_limit`].
    pub(crate) fn compaction_spec(
        &self,
        cache: Option<&ModelsCache>,
        wire_vendor: Option<&str>,
    ) -> Option<ModelSpec> {
        let vendor = wire_vendor.unwrap_or_else(|| self.rig_vendor_fallback());
        let context_window = self
            .model_context_tokens
            .or_else(|| self.max_context_tokens.map(|t| t as usize))
            .unwrap_or(defaults::MAX_CONTEXT_TOKENS as usize);
        resolve_model_spec(
            vendor,
            &self.model,
            u32::try_from(context_window).ok(),
            self.max_output_tokens,
            self.input_limit(vendor, cache),
        )
    }
}

// endregion: --- Config
