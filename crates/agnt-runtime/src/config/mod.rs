//! Configuration records, loaders, resolved paths and the credential vault.

// region:    --- Modules

pub mod agents;
pub mod cmd_refs;
pub mod copilot_tokens;
pub mod defaults;
pub mod dotenv;
pub mod env;
pub mod file_backend;
pub mod keychain_backend;
pub mod loader;
pub mod models_cache;
pub mod paths;
pub mod plugin;
pub mod pricing;
pub mod resolver;
pub mod toml_config;
pub mod types;
pub mod vault;

pub use agents::AgentsConfig;
pub use loader::{
    ConfigLoadError, load_and_resolve_config, resolve_preamble_for_model, resolve_role_config,
};
pub use models_cache::{ModelSpec, ModelsCache, ProviderSpec};
pub use paths::{
    ENV_CACHE_HOME, ENV_CONFIG_HOME, ENV_DATA_HOME, ENV_STATE_HOME, Paths, PathsConfig, PathsError,
};
pub use plugin::PluginsConfig;
pub use rig_memory::CompactionSettings;
pub use toml_config::{TomlConfigError, load};
pub use types::*;
pub use vault::{CredentialType, ProviderEntry, Vault, VaultBackendKind, VaultError};

// endregion: --- Modules

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/config/test.rs"]
mod test;

// endregion: --- Tests
