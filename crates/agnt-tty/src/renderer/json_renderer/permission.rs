//! The permission lines the JSON surface states.

use std::io::Write;

use agnt_kernel::{AutoResolution, PermissionDecision, PermissionRecord};

use super::{JsonLogRenderer, LogDetail, LogEvent, LogLevel, LogOutcome};

impl<W: Write> JsonLogRenderer<W> {
    /// The permission lines that state a refusal.
    ///
    /// A gate with no one to ask refuses by policy, and the refusal is the one
    /// fact nothing else states: the call's own settled line carries no reason.
    /// An allow states nothing new — the settled line already reports the call —
    /// which is the same rule the text surface follows. A card that was opened,
    /// answered, ignored, or abandoned has no event in this schema; the call it
    /// gated still reaches its own line.
    pub(super) fn draw_permission(&mut self, record: &PermissionRecord) {
        let denied = |content: Option<String>| LogDetail {
            outcome: Some(LogOutcome::Denied),
            content,
            ..Default::default()
        };
        match record {
            PermissionRecord::AutoResolved {
                action: AutoResolution::Deny,
                reason,
                ..
            } => self.push(
                LogEvent::PermissionDenied,
                LogLevel::Warn,
                denied(reason.clone()),
            ),
            PermissionRecord::Decided {
                decision: PermissionDecision::Deny,
                ..
            } => self.push(LogEvent::PermissionDenied, LogLevel::Warn, denied(None)),
            // A timeout means deny: the gate answered the call without a decision.
            PermissionRecord::TimedOut { .. } => {
                self.push(LogEvent::PermissionDenied, LogLevel::Warn, denied(None))
            }
            _ => {}
        }
    }
}
