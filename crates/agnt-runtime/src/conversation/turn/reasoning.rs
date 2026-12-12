//! How a turn's reasoning reaches its provider's wire.
//!
//! rig encodes the typed option per provider — chat `reasoning_effort`,
//! responses `reasoning.effort`, anthropic thinking, gemini thinking level,
//! ollama `think`. The copilot Chat route is the exception: it refuses every
//! typed option and passes only raw keys through, so the reasoning reaches the
//! backing model as a raw `reasoning_effort` value.

// region:    --- Modules

use crate::conversation::compaction::compactor::normalize_vendor;

// endregion: --- Modules

// region:    --- Types

/// How a provider's wire takes the reasoning a model spec selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReasoningDelivery {
    /// The typed option: rig's wire encodes the reasoning for its provider.
    TypedOptions,
    /// A raw `reasoning_effort` key: the copilot Chat route refuses every
    /// typed option and passes only raw keys through.
    AdditionalParams,
}

// endregion: --- Types

// region:    --- ReasoningDelivery

impl ReasoningDelivery {
    /// The delivery `provider_type`'s wire takes.
    ///
    /// `provider_type` is the config's `provider_kind`, else its `provider`, as
    /// the wire build reads it. The copilot spellings normalize to one vendor
    /// name, so the fork names the vendor once (see [`normalize_vendor`]).
    pub(crate) fn of(provider_type: &str) -> Self {
        if normalize_vendor(provider_type) == "copilot" {
            Self::AdditionalParams
        } else {
            Self::TypedOptions
        }
    }

    /// The params that carry `word` as the request's raw `reasoning_effort`.
    ///
    /// Only [`Self::AdditionalParams`] has a raw key to fill; the typed-option
    /// delivery passes its reasoning through rig's own encoding instead.
    pub(crate) fn additional_params(
        &self,
        word: &str,
    ) -> serde_json::Map<String, serde_json::Value> {
        serde_json::Map::from_iter([(
            REASONING_EFFORT_KEY.to_string(),
            serde_json::Value::String(word.to_string()),
        )])
    }
}

// endregion: --- ReasoningDelivery

// region:    --- Support

/// The raw key the Copilot Chat route relays verbatim to the backing model.
const REASONING_EFFORT_KEY: &str = "reasoning_effort";

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/conversation/turn/reasoning.rs"]
mod reasoning_test;

// endregion: --- Tests
