//! The dispositions concern: the gate lifecycle beats, never dropped.
//!
//! Delivery contract: every subscriber attached before a publish observes it,
//! in publication order, with no capacity ceiling. A gate record is the one
//! beat a surface cannot re-derive or re-read: a lost `Requested` leaves a
//! card that never opened, and a lost settle leaves it open forever. So this
//! family rides the strict fan-out instead of the lossy record stream.
//!
//! Zero retention, like every strict concern: a publish with no subscriber
//! attached is returned to the publisher, and a subscriber that attaches after
//! a publish does not see it. Replay belongs to the session store, not here.

use crate::bus::ring::{PublishError, Strict, StrictSubscription};
use crate::records::PermissionRecord;

/// Never-dropped publication of [`PermissionRecord`]s.
#[derive(Clone)]
pub struct Dispositions {
    strict: Strict<PermissionRecord>,
}

impl Dispositions {
    /// The dispositions concern. It has no capacity: the queue behind each
    /// subscriber grows with the beats it has not read yet.
    pub fn new() -> Self {
        Self {
            strict: Strict::new(),
        }
    }

    /// Publish one gate record to every live subscriber.
    pub fn publish(&self, record: PermissionRecord) -> Result<usize, PublishError> {
        self.strict.publish(record)
    }

    /// Subscribe a consumer. From here on it observes every published record.
    pub fn subscribe(&self) -> StrictSubscription<PermissionRecord> {
        self.strict.subscribe()
    }
}

impl Default for Dispositions {
    fn default() -> Self {
        Self::new()
    }
}
