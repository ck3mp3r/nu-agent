//! The agent snapshot the session's records are stamped with.
//!
//! One shared cell per session: the runtime writes the persona slug and the
//! active model identity when it is composed and again on every persona or model
//! switch, and the surfaces read it when they need the identity a record belongs
//! to.

// region:    --- Modules

use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};

// endregion: --- Modules

// region:    --- Types

/// A shared snapshot of the agent a session runs as.
///
/// The composition root creates one handle and clones it into the runtime. The
/// runtime writes both cells on construction and on every switch; anything that
/// needs the active identity reads it here rather than re-deriving it.
#[derive(Clone, Default)]
pub struct AgentContext {
    snapshot: Arc<RwLock<AgentSnapshot>>,
}

/// The values the snapshot holds.
#[derive(Default)]
struct AgentSnapshot {
    persona: Option<String>,
    model: String,
}

// endregion: --- Types

// region:    --- AgentContext Impl

impl AgentContext {
    /// Set the persona slug the snapshot carries.
    pub fn with_persona(self, persona: Option<String>) -> Self {
        self.set_persona(persona);
        self
    }

    /// Replace the persona slug. `None` means no persona is loaded.
    pub fn set_persona(&self, persona: Option<String>) {
        self.write().persona = persona;
    }

    /// Replace the active model identity.
    pub fn set_model(&self, model: String) {
        self.write().model = model;
    }

    /// The persona slug, or `None` when no persona is loaded.
    pub fn persona(&self) -> Option<String> {
        self.read().persona.clone()
    }

    /// The active model identity, empty when no runtime has set one yet.
    pub fn model(&self) -> String {
        self.read().model.clone()
    }

    /// Read the snapshot, ignoring a poisoned lock: the values are plain data,
    /// so a panic elsewhere never leaves them inconsistent.
    fn read(&self) -> RwLockReadGuard<'_, AgentSnapshot> {
        self.snapshot
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Write the snapshot, ignoring a poisoned lock.
    fn write(&self) -> RwLockWriteGuard<'_, AgentSnapshot> {
        self.snapshot
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

// endregion: --- AgentContext Impl
