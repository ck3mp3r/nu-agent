//! The one lock every session cell is taken through.

// region:    --- Modules

use std::sync::{Mutex, MutexGuard};

// endregion: --- Modules

// region:    --- Support

/// Lock `cell`, recovering the value when a previous holder panicked.
pub(super) fn lock<T>(cell: &Mutex<T>) -> MutexGuard<'_, T> {
    cell.lock().unwrap_or_else(|poison| poison.into_inner())
}

// endregion: --- Support
