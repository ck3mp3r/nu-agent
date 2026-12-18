//! TUI backend and widget test suite.
//!
//! Every test renders one entry through `RatatuiBackend` into its owned buffer
//! and asserts cells: the widgets are testable without the render loop. The
//! suite is split into topical files; shared fixtures live in `support`.

// region:    --- Modules

#[path = "banner.rs"]
mod banner;

#[path = "backend.rs"]
mod backend;

#[path = "cross_surface.rs"]
mod cross_surface;

#[path = "message.rs"]
mod message;

#[path = "notice.rs"]
mod notice;

#[path = "reasoning.rs"]
mod reasoning;

#[path = "support.rs"]
mod support;

#[path = "tool.rs"]
mod tool;

#[path = "tool_rail.rs"]
mod tool_rail;

// endregion: --- Modules
