//! Shared test doubles for the CLI mode tests.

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
