//! Tool authorization: the permission decision, the rule config and the session
//! grant cache.
//!
//! The module is split by topic. This root declares the submodules and re-exports
//! their items, so callers keep the `tools::authz::*` path.

// region:    --- Modules

mod config;
mod decision;
mod grants;
mod overlay;
mod support;

pub use config::*;
pub use decision::*;
pub use grants::*;
pub use overlay::*;

// endregion: --- Modules

// region:    --- Tests

#[cfg(test)]
use crate::tools::handler::ToolSource;
#[cfg(test)]
use std::time::Duration;

#[cfg(test)]
#[path = "../../../test/tools/authz.rs"]
mod authz_test;

// endregion: --- Tests
