//! Shared test doubles for the CLI mode tests.
//!
//! The tty doubles sit in two gated halves below this file: `tty_runtime` for the
//! scripted runtime the mode drives, `tty_fixtures` for the lanes, buffers and
//! records it publishes. Both are re-exported here, so a suite reads them through
//! `support` alone.

// region:    --- Modules

#[cfg(feature = "tty")]
#[path = "tty_fixtures.rs"]
mod tty_fixtures;

#[cfg(feature = "tty")]
#[path = "tty_runtime.rs"]
mod tty_runtime;

#[cfg(feature = "tty")]
pub(crate) use tty_fixtures::*;

#[cfg(feature = "tty")]
pub(crate) use tty_runtime::*;

// endregion: --- Modules

// region:    --- Test Support

/// A spawned observer task that never finishes on its own: it waits for the
/// process-wide channel to close.
///
/// Stands in for a plugin observer the surface owns: the surface holds the
/// handle, not the work.
pub(super) fn hanging_observer() -> tokio::task::JoinHandle<()> {
    tokio::spawn(std::future::pending())
}

// endregion: --- Test Support
