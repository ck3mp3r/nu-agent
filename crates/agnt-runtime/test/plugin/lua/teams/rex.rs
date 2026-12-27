//! The Rex adapter: the port records the flows drive when the session runs in
//! Rex, and the member verbs the add and remove flows call on it.

// region:    --- Modules

#[path = "rex/members.rs"]
mod members;

#[path = "rex/port.rs"]
mod port;

#[path = "rex/support.rs"]
pub(super) mod support;

// endregion: --- Modules
