//! `config.toml` loading tests.
//!
//! The suite is split into topical sub-files. Shared imports and fixtures live
//! here; each sub-file pulls them in with `use super::*;`.

// region:    --- Modules

mod clipboard;
mod cmd_refs;
mod discovery;
mod load;
mod mode;
mod paths;
mod pricing;
mod support;
mod theme;
mod vault_refs;

// endregion: --- Modules

use crate::config::toml_config::TomlConfigError;
use crate::config::{AgentsConfig, PluginConfig};

use super::support::load_config;
use support::*;
