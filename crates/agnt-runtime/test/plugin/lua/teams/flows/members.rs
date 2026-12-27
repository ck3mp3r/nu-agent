//! The member flows: remove takes one member back out, and dismiss clears the team
//! record. The add flow's own tests live in `add.rs`.

// region:    --- Modules

#[path = "members/dismiss.rs"]
mod dismiss;

#[path = "members/remove.rs"]
mod remove;

// endregion: --- Modules
