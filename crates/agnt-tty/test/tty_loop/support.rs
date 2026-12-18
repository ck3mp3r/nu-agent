//! The loop's seams the suites share: the scripted input source, the message and
//! catalog builders, the paint-stream reader, and the writer every paint test
//! reads back. No terminal, no bus, no turn.
//!
//! The recording doubles that stand in for the executor's hands live beside this
//! file, one per lane: `support_log` for the sink and `support_executors` for the
//! raw switch, the gate, the selection, the cancel request and the turn runner.
//! Each is a handle: the test keeps one and hands the other to the type under
//! test, so an assertion names a call the executor made rather than a state it
//! left behind.
//!
//! The seams themselves sit in topical sub-files below this one: `source` for the
//! scripted input, `script` for the messages a turn leaves, `catalogs` for the
//! picker pools, `paint_stream` for the writer and the regions it painted,
//! `drawer` for the session's item list, and `gate` for the ask a gate draws. Every
//! item is re-exported here, so a suite reads them through `support` alone.

// region:    --- Modules

#[cfg(test)]
#[path = "support/catalogs.rs"]
mod catalogs;

#[cfg(test)]
#[path = "support/drawer.rs"]
mod drawer;

#[cfg(test)]
#[path = "support/gate.rs"]
mod gate;

#[cfg(test)]
#[path = "support/paint_stream.rs"]
mod paint_stream;

#[cfg(test)]
#[path = "support/script.rs"]
mod script;

#[cfg(test)]
#[path = "support/source.rs"]
mod source;

pub(crate) use catalogs::*;
pub(crate) use drawer::*;
pub(crate) use gate::*;
pub(crate) use paint_stream::*;
pub(crate) use script::*;
pub(crate) use source::*;

// endregion: --- Modules

use std::sync::{Mutex, MutexGuard};

// region:    --- Support

/// The lock behind every double's handle, in this file and its siblings: a double
/// is shared between the test and the type under test and never a race, so a
/// poisoned lock is read on.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poison| poison.into_inner())
}

// endregion: --- Support
