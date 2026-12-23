//! The clipboard seam: the yank's copy through the pasteboard and through OSC 52,
//! the environment's choice between them, the escapes each path emits, and the
//! mouse selection's copy on release.
//!
//! The suite is split into topical sub-files; each pulls the shared fixtures in with
//! `use super::*;`.

// region:    --- Modules

#[path = "clipboard/mouse_copy.rs"]
mod mouse_copy;

#[path = "clipboard/osc52.rs"]
mod osc52;

#[path = "clipboard/pasteboard.rs"]
mod pasteboard;

#[path = "clipboard/routes.rs"]
mod routes;

#[path = "clipboard/support.rs"]
mod support;

use support::*;

// endregion: --- Modules
