//! The cells a `NuCompactor` holds: the constructors, the setters and
//! accessors that read and write them, and the locks they take.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::bus::Bus;

use rig::DynModel;
use rig::catalog::ModelSpec;
use rig::operation::Completion;
use rig_memory::CompactionSettings;

use super::NuCompactor;

impl NuCompactor {
    /// Construct a `NuCompactor` that owns its model.
    pub fn new(
        model: DynModel<Completion>,
        bus: Bus,
        settings: CompactionSettings,
        spec: Option<ModelSpec>,
    ) -> Self {
        Self::from_shared_model(Arc::new(Mutex::new(Some(model))), bus, settings, spec)
    }

    /// Construct a `NuCompactor` from an existing shared model.
    ///
    /// Unlike `new()`, which creates its own internal cell, this takes an
    /// external `Arc` so the same model can be shared with other consumers
    /// (e.g. `HookChain`). A `set_model()` call through the shared `Arc` from
    /// outside is visible to the next `compact()` call — and so is an `install`
    /// that fills a cell which started empty.
    pub fn from_shared_model(
        model_arc: Arc<Mutex<Option<DynModel<Completion>>>>,
        bus: Bus,
        settings: CompactionSettings,
        spec: Option<ModelSpec>,
    ) -> Self {
        Self {
            model: model_arc,
            bus,
            settings,
            spec: Arc::new(Mutex::new(spec)),
            preamble: Arc::new(Mutex::new(None)),
            overflowed: Arc::new(Mutex::new(false)),
        }
    }

    /// Swap the model used by subsequent `compact()` calls.
    ///
    /// Locks the shared inner model and replaces it. Any in-flight `compact()`
    /// call keeps the model clone it already took, so it finishes with the old
    /// model; the next call uses the new one.
    pub fn set_model(&self, model: DynModel<Completion>) {
        *self.lock_model() = Some(model);
    }

    /// Set the planning spec `compact()` sizes its summary against.
    ///
    /// The spec follows the active model: the caller re-resolves it whenever it
    /// builds a model ([`ModelSlot::ensure`](super::super::super::state::provider::ModelSlot)),
    /// so a switched-to model is planned against its own window instead of the
    /// one the session started on. `None` disables compaction for the session.
    pub fn set_spec(&self, spec: Option<ModelSpec>) {
        *self.lock_spec() = spec;
    }

    /// Set the session's system preamble `summarize` leads every summary request
    /// with.
    ///
    /// The runtime sets the preamble a turn ran under, so a persona or preamble
    /// change reaches the next summary request; `None` sends a request with no
    /// instructions section, as before the preamble was wired in.
    pub(crate) fn set_preamble(&self, preamble: Option<String>) {
        *self.lock_preamble() = preamble;
    }

    /// The settings this compactor compacts with: rig's `[compaction]` table.
    pub(crate) fn settings(&self) -> CompactionSettings {
        self.settings
    }

    /// Record that the last completion was refused as too long, so the next
    /// decision compacts for even when the estimate says the request fits.
    pub(crate) fn mark_overflowed(&self) {
        *self.lock_overflowed() = true;
    }

    /// Take the overflow record, leaving it clear: one refusal schedules one
    /// compaction.
    pub(crate) fn take_overflowed(&self) -> bool {
        std::mem::take(&mut *self.lock_overflowed())
    }

    /// The spec this compactor plans against, `None` when compaction is
    /// disabled for the session.
    pub fn spec(&self) -> Option<ModelSpec> {
        self.lock_spec().clone()
    }

    /// The model this compactor summarizes with, cloned from the shared slot:
    /// `None` while the slot holds no model, which is before its first build.
    ///
    /// Not the spec [`Self::spec`] returns: that one is built from our config
    /// and carries no pricing. This model's own `spec()` is the catalog-bound
    /// one, priced.
    pub fn model(&self) -> Option<DynModel<Completion>> {
        self.lock_model().clone()
    }

    /// The shared model slot, recovered if a swap panicked mid-write.
    fn lock_model(&self) -> MutexGuard<'_, Option<DynModel<Completion>>> {
        self.model.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The shared planning spec, recovered if a swap panicked mid-write.
    fn lock_spec(&self) -> MutexGuard<'_, Option<ModelSpec>> {
        self.spec.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The shared preamble, recovered if a write panicked mid-update.
    pub(super) fn lock_preamble(&self) -> MutexGuard<'_, Option<String>> {
        self.preamble.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The overflow record, recovered if a writer panicked mid-update.
    fn lock_overflowed(&self) -> MutexGuard<'_, bool> {
        self.overflowed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}
