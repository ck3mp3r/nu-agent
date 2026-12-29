//! The compactor: summarizes a conversation's older messages with the LLM and
//! splices the summary in through rig-memory's compaction machinery.
//!
//! `NuCompactor` is invoked directly by the `HookChain` compaction logic. It
//! owns rig-memory's `CompactionSettings` and the `ModelSpec` the summary is
//! fitted to, and it emits TUI events on the bus while the summary streams.
//!
//! The module is split by topic: this root holds the type and declares the
//! submodules, so `compaction::compactor::*` keeps its paths. The cells a
//! compactor holds and the code that reads and writes them live in `cells`; the
//! compaction flow, and the spec it is planned against, live in `run`.

// region:    --- Modules

mod cells;
mod run;

pub(crate) use run::normalize_vendor;
pub use run::{CompactionOutcome, resolve_model_spec};

// endregion: --- Modules

use std::sync::{Arc, Mutex};

use crate::bus::Bus;

use rig::DynModel;
use rig::catalog::ModelSpec;
use rig::operation::Completion;
use rig_memory::CompactionSettings;

/// A compactor that summarizes a conversation's older messages with the LLM and
/// splices the summary in through rig-memory.
///
/// The model is held as `Arc<Mutex<Option<DynModel<Completion>>>>` so it can be
/// swapped at runtime via `set_model()` — `DynModel` is rig's erased, cloneable
/// model handle, so the concrete type stays fixed regardless of provider. The
/// runtime shares its own cell, so a model rebuilt after a switch reaches
/// `compact()` as well. The cell is empty until a model is installed in it: a
/// runtime that composes with its model slot pending starts the compactor
/// empty, and the first build fills it. `compact()` reports that emptiness as a
/// failure rather than summarizing with a model no one built.
///
/// The planning spec is held the same way, through `set_spec()`: it follows the
/// active model, so a switched-to model is planned against its own window. A
/// `None` spec means the configured provider resolved to no rig provider id:
/// compaction is disabled for the session, and `compact()` emits
/// `CompactionRecord::Failed` and returns `Err` rather than reporting a silent
/// success.
///
/// The session's system preamble is held the same way, through
/// `set_preamble()`: `summary` leads every summary request with it, so the
/// summary carries the constraints that steer the session. It is `None` until
/// the runtime sets the preamble a turn ran under.
pub struct NuCompactor {
    model: Arc<Mutex<Option<DynModel<Completion>>>>,
    bus: Bus,
    settings: CompactionSettings,
    spec: Arc<Mutex<Option<ModelSpec>>>,
    /// The session's system preamble, as the runtime last built it for a turn.
    preamble: Arc<Mutex<Option<String>>>,
    /// Whether the last completion was refused as too long: the decision
    /// compacts for even then, since the summary before it may have gone in
    /// after its prompt.
    overflowed: Arc<Mutex<bool>>,
}

impl Clone for NuCompactor {
    fn clone(&self) -> Self {
        Self {
            model: Arc::clone(&self.model),
            bus: self.bus.clone(),
            settings: self.settings,
            spec: Arc::clone(&self.spec),
            preamble: Arc::clone(&self.preamble),
            overflowed: Arc::clone(&self.overflowed),
        }
    }
}
