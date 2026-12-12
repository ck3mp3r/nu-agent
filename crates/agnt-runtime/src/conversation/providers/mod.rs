//! Provider clients and the facts a turn's wire is bound to.
//!
//! The vendor builders — environment, base URL, and auth headers — live in the
//! `clients` submodule; the cached client and its key in `cache`; and the catalog
//! facts a wire encodes and prices with in `facts`.

// region:    --- Modules

mod cache;
pub(crate) mod clients;
mod facts;

pub use cache::{CachedProviderClient, ClientCacheKey};
pub use clients::copilot_device_login;
pub(super) use clients::{
    build_anthropic_client, build_copilot_client, build_ollama_client, build_openai_client,
};

// endregion: --- Modules

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/conversation/providers.rs"]
mod providers_test;

#[cfg(all(test, feature = "integration"))]
#[path = "../../../test/conversation/providers_integration.rs"]
mod providers_integration_test;

#[cfg(all(test, feature = "integration"))]
#[path = "../../../test/conversation/providers_credentials.rs"]
mod providers_credentials_test;

// endregion: --- Tests
