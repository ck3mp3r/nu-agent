//! The four mutation flows: spawn, add, remove and dismiss, driven through the
//! stubbed muxers and the stub card server, with the state file read back after each
//! call.

// region:    --- Modules

#[path = "flows/add.rs"]
mod add;

#[path = "flows/members.rs"]
mod members;

#[path = "flows/spawn.rs"]
mod spawn;

#[path = "flows/support.rs"]
pub(super) mod support;

// endregion: --- Modules
