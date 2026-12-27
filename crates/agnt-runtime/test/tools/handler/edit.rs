//! Edit tool test suite.
//!
//! The suite is split into topical sub-files — `apply`, `contract_errors` and
//! `preview`, declared below. The items they share are declared in this module,
//! and each sub-file pulls them in with `use super::*;`.

// region:    --- Modules

#[path = "edit/apply.rs"]
mod apply;
#[path = "edit/chain.rs"]
mod chain;
#[path = "edit/contract_errors.rs"]
mod contract_errors;
#[path = "edit/face.rs"]
mod face;
#[path = "edit/misses.rs"]
mod misses;
#[path = "edit/preview.rs"]
mod preview;
#[path = "edit/range.rs"]
mod range;

// endregion: --- Modules

use super::*;
use crate::tools::handler::builtin_tool::{BlockingTool, CancelProbe, Previewable};
use crate::types::ToolResultContent;
use agnt_kernel::bus::CancelTx;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// A sub-file's `super::` is this module root, so the imports and the `Result`
// alias the three suites share are declared here.

/// A probe over a fresh cancel channel nothing publishes on.
fn probe() -> CancelProbe {
    CancelProbe::new(&CancelTx::new("test", 8))
}
