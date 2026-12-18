//! The log length the turn's writing attempt started from.
//!
//! Recovery's moved-log guard compares the store it loads with this count: a log
//! whose length moved since the writing attempt started is left alone. The turn
//! reads the count once, before its first pass, and again after a write the turn
//! itself made to the log — an auto-compaction's between-runs splice rewrites the
//! store, so the second pass starts from the spliced length and does not mistake
//! the turn's own write for a foreign one.
//!
//! The count is a shared cell rather than a return value because a failed run
//! reports it after the future that moved it has already ended.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

// region:    --- Types

/// The number of messages the session's rig log held when the turn's current
/// writing attempt started.
#[derive(Clone, Debug)]
pub(crate) struct AttemptStart {
    count: Arc<AtomicUsize>,
}

// endregion: --- Types

// region:    --- Implementations

impl AttemptStart {
    /// An attempt that starts from a log of `count` messages.
    pub(crate) fn new(count: usize) -> Self {
        Self {
            count: Arc::new(AtomicUsize::new(count)),
        }
    }

    /// The length the current attempt starts from.
    pub(crate) fn count(&self) -> usize {
        self.count.load(Ordering::SeqCst)
    }

    /// Restart from a log of `count` messages: the turn wrote the log itself, so
    /// the next attempt starts from what its own write left.
    pub(crate) fn restart_at(&self, count: usize) {
        self.count.store(count, Ordering::SeqCst);
    }
}

// endregion: --- Implementations
