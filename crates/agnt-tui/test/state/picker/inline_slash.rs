//! Inline slash suggestion test suite.
//!
//! The suite is split into topical sub-files. Shared imports and the helper
//! re-exports live here; each sub-file pulls them in with `use super::*;`.

// region:    --- Modules

#[path = "inline_slash/accept.rs"]
mod accept;

#[path = "inline_slash/lifecycle.rs"]
mod lifecycle;

#[path = "inline_slash/movement.rs"]
mod movement;

#[path = "inline_slash/plugin_commands.rs"]
mod plugin_commands;

#[path = "inline_slash/support.rs"]
mod support;

use super::*;

use support::*;

// endregion: --- Modules
