//! The plugin load gate: whether a submitted prompt may run yet, and until when
//! it waits for the session's plugin load.
//!
//! The loop composes the runtime before the plugins finish loading, so the
//! catalog a turn dispatches on excludes every plugin still loading. A prompt
//! submitted in that window is held here, so no turn runs against that partial
//! catalog, and the wait is bounded: a load that wedges frees the input at
//! [`PLUGIN_GATE_TIMEOUT`] instead of holding the session.

use std::time::Duration;

use tokio::time::Instant;

// region:    --- Constants

/// How long a submitted prompt waits for the session's plugin load before the
/// gate gives up and lets the turn run without the plugins that have not landed.
///
/// The load bounds each plugin's engine work, but not the engine builds, the
/// script parses, or the number of plugins a directory holds, so the wait is
/// bounded here instead: the session's input is never held longer than this.
pub(crate) const PLUGIN_GATE_TIMEOUT: Duration = Duration::from_secs(30);

// endregion: --- Constants

// region:    --- Types

/// Whether a prompt must wait for the session's plugin load, and until when.
///
/// One gate per loop: the loop opens it when the host lands, or when the wait
/// gives up, and never closes it again.
#[derive(Debug, Default)]
pub(crate) struct PluginSubmitGate {
    /// The session's plugin load has not landed: a prompt submitted now waits.
    pending: bool,
    /// The instant the wait gives up, set when a prompt is first held.
    deadline: Option<Instant>,
}

// endregion: --- Types

// region:    --- Constructors

impl PluginSubmitGate {
    /// A gate that holds prompts until the session's plugin load lands.
    pub(crate) fn pending() -> Self {
        Self {
            pending: true,
            deadline: None,
        }
    }
}

// endregion: --- Constructors

// region:    --- Accessors

impl PluginSubmitGate {
    /// Whether a prompt submitted now waits for the session's plugin load.
    pub(crate) fn is_pending(&self) -> bool {
        self.pending
    }

    /// The instant the wait gives up, once a prompt is held.
    ///
    /// `None` while the gate is open and while nothing has been held yet: a
    /// session nobody types into pays no deadline.
    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.deadline
    }
}

// endregion: --- Accessors

// region:    --- Setters

impl PluginSubmitGate {
    /// Hold a prompt: the wait is bounded from now.
    ///
    /// The first held prompt sets the instant; a later one keeps it, so a run
    /// of prompts does not push the give-up further out.
    pub(crate) fn hold(&mut self) {
        if self.deadline.is_none() {
            self.deadline = Some(Instant::now() + PLUGIN_GATE_TIMEOUT);
        }
    }

    /// Open the gate: the load landed, or the wait gave up.
    pub(crate) fn release(&mut self) {
        self.pending = false;
        self.deadline = None;
    }
}

// endregion: --- Setters
