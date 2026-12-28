//! The facts concern: latest-wins snapshots of kernel state.
//!
//! Delivery contract: latest-wins and droppable. Every record is a whole
//! value for its field family, so a consumer that lags loses intermediate
//! snapshots and never a state: folding the surviving suffix reaches the
//! latest state for every field. Facts carry state only — no commands, no
//! prompt content, and nothing a caller waits on.
//!
//! Attaching is a fold, not a subscribe: the concern retains the latest record
//! per field family, and a new subscription replays each family's current value
//! before it goes live. "Published before anyone subscribed" therefore stops
//! existing for state, and a panel that attaches late still draws what the
//! kernel already knows.

use std::collections::BTreeMap;
use std::sync::RwLock;
use std::sync::{Arc, PoisonError};

use crate::bus::events::FactRecord;
use crate::bus::ring::{PublishError, Ring, Subscription};

/// The facts ring's capacity.
///
/// Each field family publishes a whole snapshot per change, so a modest ring
/// holds every field's latest value many times over. A consumer that stalls
/// re-syncs at the tail and folds the surviving suffix.
const FACTS_CAPACITY: usize = 256;

/// One field family: the record's variant ordinal, plus the instance the
/// variant is about when it carries one (a server, a plugin).
///
/// Ordered so a snapshot replays in a deterministic family order — a consumer
/// that folds in any order reaches the same state, and a test that reads the
/// replay sees the same sequence every run.
type FamilyKey = (u8, Option<String>);

impl FactRecord {
    /// The family this record belongs to.
    pub(crate) fn family_key(&self) -> FamilyKey {
        match self {
            Self::WorkerPhase(_) => (0, None),
            Self::PermissionGate(_) => (1, None),
            Self::SessionUsage(_) => (2, None),
            Self::ActiveModelIdentity(_) => (3, None),
            Self::ActiveAgentIdentity(_) => (4, None),
            Self::ActivePersonaIcon(_) => (5, None),
            Self::ContextWindowMaxTokens(_) => (6, None),
            Self::McpServerState { server, .. } => (7, Some(server.clone())),
            Self::McpVisibleToolTotal(_) => (8, None),
            Self::McpVisibleToolCount { server, .. } => (9, Some(server.clone())),
            Self::McpVisibleToolNames { server, .. } => (10, Some(server.clone())),
            Self::CommandAvailability(_) => (11, None),
            Self::PluginLoaded { name, .. } => (12, Some(name.clone())),
            Self::PluginSkipped { name, .. } => (13, Some(name.clone())),
            Self::ToolPermissions { .. } => (14, None),
        }
    }
}

/// Latest-wins publication of [`FactRecord`]s, with the latest value of every
/// family retained for the next attach.
#[derive(Clone)]
pub struct Facts {
    ring: Ring<FactRecord>,
    latest: Arc<RwLock<BTreeMap<FamilyKey, FactRecord>>>,
}

impl Facts {
    /// The facts concern with its standard capacity.
    pub fn new() -> Self {
        Self {
            ring: Ring::with_capacity(FACTS_CAPACITY),
            latest: Arc::new(RwLock::new(BTreeMap::new())),
        }
    }

    /// The ring capacity a consumer compares its lag against.
    pub fn capacity() -> usize {
        FACTS_CAPACITY
    }

    /// Publish one snapshot: the family's retained value is replaced, then the
    /// record rides the ring as before.
    pub fn publish(&self, fact: FactRecord) -> Result<usize, PublishError> {
        self.lock_latest().insert(fact.family_key(), fact.clone());
        self.ring.publish(fact)
    }

    /// Subscribe a consumer: each family's latest value first, in family order,
    /// then live publications.
    ///
    /// The retained map stays locked across the attach. A publish that lands in
    /// between would otherwise insert its family's new value and ring it while
    /// this subscriber is not yet attached — losing the record and leaving the
    /// consumer folding the older value forever. Holding the guard serializes
    /// that publish after the attach, so its record arrives live; `publish`
    /// releases the lock before its ring call, so there is no order inversion.
    pub fn subscribe(&self) -> Subscription<FactRecord> {
        let latest = self.lock_latest();
        let snapshot: Vec<FactRecord> = latest.values().cloned().collect();
        let subscription = self.ring.subscribe_with(snapshot);
        drop(latest);
        subscription
    }

    /// The number of active subscribers.
    pub fn subscriber_count(&self) -> usize {
        self.ring.subscriber_count()
    }

    /// The retained map, recovered if a publisher panicked while holding it.
    fn lock_latest(&self) -> std::sync::RwLockWriteGuard<'_, BTreeMap<FamilyKey, FactRecord>> {
        self.latest.write().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Default for Facts {
    fn default() -> Self {
        Self::new()
    }
}

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/bus/tool_permissions.rs"]
mod tool_permissions_test;

// endregion: --- Tests
