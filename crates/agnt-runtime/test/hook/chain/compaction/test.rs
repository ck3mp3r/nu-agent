//! Compaction tests for the hook chain.
//!
//! The suite is split into topical sub-files. Shared fixtures live in
//! `support`; each sub-file pulls in the chain root with `use super::super::*;`
//! and this module, fixtures included, with `use super::*;`.

// region:    --- Modules

#[path = "availability.rs"]
mod availability;

#[path = "decide.rs"]
mod decide;

#[path = "metering.rs"]
mod metering;

#[path = "settings.rs"]
mod settings;

#[path = "store.rs"]
mod store;

#[path = "stream.rs"]
mod stream;

#[path = "support.rs"]
mod support;

#[path = "transcript.rs"]
mod transcript;

#[path = "worker.rs"]
mod worker;

// endregion: --- Modules

use support::*;
