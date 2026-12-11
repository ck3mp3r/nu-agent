//! Filesystem primitives: read a window of a file, then plan and apply a write.
//!
//! The module is split by topic. This root declares the submodules and re-exports
//! their items, so callers keep the `tools::fs::core::*` path.

// region:    --- Modules

mod create;
mod edit;
mod range;
mod read;
mod support;
mod types;

pub use create::*;
pub use edit::*;
pub use range::*;
pub use read::*;
pub use support::*;
pub use types::*;

pub(crate) use support::numbered_lines;

// endregion: --- Modules
