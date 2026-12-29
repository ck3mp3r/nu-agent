//! Status popup help test suite.
//!
//! The suite is split into topical sub-files. The shared helper library lives
//! in `support` and is re-exported here, so
//! `crate::runtime::status::help_test` keeps the item set its consumers import.

// region:    --- Modules

#[path = "help/scroll_title.rs"]
mod scroll_title;

#[path = "help/status_rows.rs"]
mod status_rows;

#[path = "help/status_shape.rs"]
mod status_shape;

#[path = "help/support.rs"]
mod support;

pub(crate) use support::*;

// endregion: --- Modules
