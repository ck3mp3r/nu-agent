//! Plugin-load submit gate suite.
//!
//! The suite is split into topical sub-files. Shared imports and the fixture
//! re-exports live here; each sub-file pulls them in with `use super::*;`.

// region:    --- Modules

#[path = "plugin_gate/hold.rs"]
mod hold;
#[path = "plugin_gate/release.rs"]
mod release;
#[path = "plugin_gate/support.rs"]
mod support;

// endregion: --- Modules

use super::*;

use support::*;
