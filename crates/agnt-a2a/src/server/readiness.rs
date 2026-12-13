//! The boot-complete signal: one monotonic cell the boot sequence flips and the
//! readiness route reads.
//!
//! The cell lives in the shared server state, so the crash-restart loop's
//! rebuilt router reads the same value the handle flipped. That carry-over is
//! tested by the loop's own act rather than by crashing a server: a restart
//! builds a router from a fresh `state.clone()`, so
//! `test_server_ready_survives_a_router_rebuild` serves a router, flips the cell,
//! drops the listener, and serves a router rebuilt from the same state — it
//! answers ready without a second flip. `test_server_readiness_cell_is_shared_across_clones`
//! pins the mechanism under it: a clone shares the one `Arc<AtomicBool>`.
//!
//! Full crash injection stays out of reach, and this records why instead of
//! leaving the property silently untested: `axum::serve` reports a mid-flight
//! failure only from its own accept loop, with no seam a test can drive, and the
//! loop is spawned inside `start_with_transport`, so injecting an error source
//! would mean parameterizing the loop's listener and service — a structural
//! change out of proportion to a property the rebuild test already proves. The
//! one rebind path a test could reach (an occupied port) retries on a fixed
//! five-second sleep, so it would be slow and still not deterministic.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

// region:    --- Types

/// Whether the harness behind this server is fully booted.
///
/// Created not-ready, flipped once by the boot sequence, then read by every
/// probe. A clone shares the cell; the value only ever moves from not-ready to
/// ready.
#[derive(Clone, Debug, Default)]
pub(crate) struct Readiness(Arc<AtomicBool>);

// endregion: --- Types

// region:    --- Readiness

impl Readiness {
    /// Announce that the harness is booted and able to serve A2A work.
    ///
    /// Idempotent: a second announcement leaves the ready value in place.
    pub(crate) fn mark_ready(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Whether the boot sequence has announced readiness.
    pub(crate) fn is_ready(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

// endregion: --- Readiness
