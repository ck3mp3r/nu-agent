//! Shared fixtures for the teams twin's tests: the shipped Lua script and its
//! Nushell twin, the twin's manifest read from its own text, the pane state file,
//! the persona directory the host reads its slugs from, the herdr and rex stubs,
//! the card server and the environment guard the ladder reads.

// region:    --- Modules

#[path = "fixtures/argvs.rs"]
mod argvs;

#[path = "fixtures/cards.rs"]
mod cards;

#[path = "fixtures/engines.rs"]
mod engines;

#[path = "fixtures/env.rs"]
mod env;

#[path = "fixtures/herdr.rs"]
mod herdr;

#[path = "fixtures/manifest.rs"]
mod manifest;

#[path = "fixtures/paths.rs"]
mod paths;

#[path = "fixtures/rex.rs"]
mod rex;

pub(super) use argvs::*;
pub(super) use cards::*;
pub(super) use engines::*;
pub(super) use env::*;
pub(super) use herdr::*;
pub(super) use manifest::*;
pub(super) use paths::*;
pub(super) use rex::*;

// endregion: --- Modules
