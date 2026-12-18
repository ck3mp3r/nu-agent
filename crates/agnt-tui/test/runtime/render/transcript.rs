//! Unit tests for the transcript render pane.
//!
//! The suite is split into topical sub-files. Shared imports and the helper
//! re-exports live here; each sub-file pulls them in with `use super::*;`.

// region:    --- Modules

#[path = "transcript/layout.rs"]
mod layout;

#[path = "transcript/oracle.rs"]
mod oracle;

#[path = "transcript/colour.rs"]
mod colour;

#[path = "transcript/boot.rs"]
mod boot;

#[path = "transcript/cursor.rs"]
mod cursor;

#[path = "transcript/chrome_rows.rs"]
mod chrome_rows;

#[path = "transcript/display.rs"]
mod display;

#[path = "transcript/padding.rs"]
mod padding;

#[path = "transcript/preview.rs"]
mod preview;

#[path = "transcript/render_loop.rs"]
mod render_loop;

#[path = "transcript/row_cache.rs"]
mod row_cache;

#[path = "transcript/scrollbar.rs"]
mod scrollbar;

#[path = "transcript/stream_replay.rs"]
mod stream_replay;

#[path = "transcript/separators.rs"]
mod separators;

#[path = "transcript/support.rs"]
mod support;

#[path = "transcript/yank.rs"]
mod yank;

// The monolith resolved `super::<item>` against `crate::runtime::render`.
// Sub-files now resolve `super::` against this module root, so the shared
// fixtures are re-exported here.
use support::*;

// endregion: --- Modules
