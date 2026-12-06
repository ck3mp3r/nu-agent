//! The surface's preview-refresh trigger: a debounced resize and a theme commit
//! each ask the session to re-render the cards the transcript tracks, and the
//! answers land on the cards they name.
//!
//! The producer is the runtime's. This module owns when the surface asks — a
//! resize burst settles before one refresh answers it, a theme commit asks at
//! once — and where each answer lands.

use std::time::{Duration, Instant};

use agnt_runtime::plugin::PendingPreview;

use super::RuntimeCoordinator;

impl RuntimeCoordinator {
    /// How long a resize burst settles before the cards are re-rendered: a user
    /// drags a window edge, and one refresh answers the whole drag.
    pub(super) const PREVIEW_REFRESH_DEBOUNCE: Duration = Duration::from_millis(150);

    /// Arm a refresh for `due`. A resize pushes the deadline out, so a burst pays
    /// one re-render; a theme commit arms it for now, because nothing is settling.
    pub(super) fn arm_preview_refresh(&mut self, due: Instant) {
        self.preview_refresh_due = Some(due);
    }

    /// The calls an armed refresh owns, once its deadline has passed; `None`
    /// while one is still settling, and `None` when the surface tracks no call to
    /// ask for.
    ///
    /// A card follows the terminal it is drawn into for the call's whole life:
    /// every tracked call is named, whether it still waits at the gate or has
    /// since settled, each with the arguments its own entry holds. The runtime
    /// decides which of them its plugin can re-render.
    pub(crate) fn take_due_preview_refresh(&mut self, now: Instant) -> Option<Vec<PendingPreview>> {
        let due = self.preview_refresh_due?;
        if now < due {
            return None;
        }
        self.preview_refresh_due = None;
        let calls: Vec<PendingPreview> = self
            .state
            .tool
            .tracked_calls(&self.state.transcript)
            .into_iter()
            .map(|call| {
                PendingPreview::new(
                    call.id().as_str(),
                    call.name.0.clone(),
                    call.arguments.clone(),
                )
            })
            .collect();
        if calls.is_empty() {
            return None;
        }
        Some(calls)
    }

    /// Fold the session's answers into the cards they name. Returns whether a
    /// card changed.
    ///
    /// A call still waiting at the gate takes its answer through the gate's own
    /// card path; a call the surface has since settled keeps the row it was drawn
    /// on, and its answer re-derives that row's preview. A call the surface never
    /// tracked changes nothing, and an answer that derives no card leaves the last
    /// card in place.
    pub(crate) fn apply_preview_refreshes(&mut self, refreshed: Vec<(String, String)>) -> bool {
        let state = &mut self.state;
        let pending = state.tool.open_calls(&state.transcript);
        let tracked = state.tool.tracked_calls(&state.transcript);
        let mut changed = false;
        for (call_id, content) in refreshed {
            if let Some(call) = pending.iter().find(|call| call.id().as_str() == call_id) {
                changed |= state.tool.set_preview_for_call(
                    &mut state.transcript,
                    call,
                    true,
                    Some(&content),
                );
                continue;
            }
            if let Some(call) = tracked.iter().find(|call| call.id().as_str() == call_id) {
                changed |=
                    state
                        .tool
                        .set_settled_preview(&mut state.transcript, call, Some(&content));
            }
        }
        changed
    }
}
