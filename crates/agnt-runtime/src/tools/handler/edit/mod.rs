//! The `edit` tool: arguments, operation resolution, the answer contract, and
//! the permission gate's preview.
//!
//! The module is split by topic. This root declares the submodules and re-exports
//! the items callers name, so `tools::handler::edit::*` keeps its paths.

// region:    --- Modules

mod errors;
mod misses;
mod preview;
mod resolve;
mod response;
mod tool;
mod types;

pub use tool::EditTool;
pub use types::{EditToolMode, parse_edit_mode};

#[cfg(test)]
#[path = "../../../../test/tools/handler/edit.rs"]
mod tests;

// endregion: --- Modules
