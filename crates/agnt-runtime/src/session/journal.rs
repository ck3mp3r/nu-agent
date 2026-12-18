use super::blocking::on_pool;
use super::factory::RigStoreConfig;
use super::memory_error::MemoryError;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How many sessions' rig-memory stores stay open at once.
///
/// A store is opened on first use and kept, so a long-lived process that
/// touches many sessions would otherwise hold one open store per session for
/// its whole life. The oldest open store is dropped when the bound is reached;
/// a turn that still holds it keeps it alive through its `Arc`, and the next
/// access reopens it.
const OPEN_STORES: usize = 32;

/// The rig-memory stores the agent writes the conversation through.
///
/// The agent writes the conversation through rig; this type only reads. A
/// session's store is opened on first use and kept, so repeated reads do not
/// reopen it.
///
/// ## Token tracking
///
/// Token counts are NOT tracked inside `CachedMemory`. Token counts are managed
/// by `MemoryState` in the executor layer.
pub struct CachedMemory {
    /// How the rig-memory store of a session is made.
    rig: RigStoreConfig,
    /// The rig-memory store of each session, made on first use.
    rig_stores: Arc<Mutex<OpenStores>>,
}

/// The open rig-memory stores, oldest first.
#[derive(Default)]
struct OpenStores {
    stores: HashMap<String, Arc<dyn rig_memory::Store>>,
    order: VecDeque<String>,
}

impl Clone for CachedMemory {
    fn clone(&self) -> Self {
        Self {
            rig: self.rig.clone(),
            rig_stores: Arc::clone(&self.rig_stores),
        }
    }
}

impl std::fmt::Debug for CachedMemory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CachedMemory").finish_non_exhaustive()
    }
}

impl CachedMemory {
    /// Create a new `CachedMemory` backed by the given rig-memory store config.
    pub fn new(rig: RigStoreConfig) -> Self {
        Self {
            rig,
            rig_stores: Arc::new(Mutex::new(OpenStores::default())),
        }
    }

    /// The rig-memory store of `session_id`, made on first use and kept.
    ///
    /// At most `OPEN_STORES` stores stay open; the oldest is dropped when the
    /// bound is reached.
    ///
    /// # Errors
    ///
    /// When the store cannot be opened.
    pub async fn rig_store(
        &self,
        session_id: &str,
    ) -> Result<Arc<dyn rig_memory::Store>, MemoryError> {
        if let Some(store) = self.open_store(session_id) {
            return Ok(store);
        }
        let store = self.rig.open(session_id).await.map_err(MemoryError::from)?;
        self.keep_store(session_id, &store);
        Ok(store)
    }

    /// The ids of the sessions the rig-memory store holds.
    ///
    /// The ids of the stores already opened are included: an in-memory
    /// backend keeps nothing across opens, so its cache is the only record of
    /// the sessions it holds.
    ///
    /// # Errors
    ///
    /// When the store cannot be listed.
    pub async fn session_ids(&self) -> Result<Vec<String>, MemoryError> {
        let mut ids = self.rig.session_ids().await.map_err(MemoryError::from)?;
        let opened: Vec<String> = self.open_stores().stores.keys().cloned().collect();
        for id in opened {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        ids.sort();
        Ok(ids)
    }

    /// Whether the rig-memory store holds a log for `session_id`.
    ///
    /// A store already opened counts as holding its session. Otherwise the
    /// store is opened without keeping it, so probing an absent session does
    /// not register it.
    ///
    /// # Errors
    ///
    /// When the store cannot be opened or listed.
    pub async fn rig_holds(&self, session_id: &str) -> Result<bool, MemoryError> {
        if self.open_store(session_id).is_some() {
            return Ok(true);
        }
        let store = self.rig.open(session_id).await.map_err(MemoryError::from)?;
        let session = session_id.to_owned();
        let logs = on_pool(move || store.logs())
            .await
            .map_err(MemoryError::backend)?
            .map_err(MemoryError::backend)?;
        Ok(logs.iter().any(|log| log == &session))
    }

    /// Log what reading the session repaired, such as an image whose blob is
    /// gone, and return them. A store that cannot be read is logged too: the
    /// session still opens, and the next save reports the failure.
    pub async fn warn_repairs(&self, session_id: &str) -> Vec<rig_memory::Repair> {
        let store = match self.rig_store(session_id).await {
            Ok(store) => store,
            Err(error) => {
                log::warn!("Failed to open the session store: {error}");
                return Vec::new();
            }
        };
        match on_pool(move || rig_memory::Session::read(&*store)).await {
            Ok(Ok(session)) => {
                for repair in &session.repairs {
                    log::warn!("session repair: {repair}");
                }
                session.repairs
            }
            Ok(Err(error)) => {
                log::warn!("Failed to read the session: {error}");
                Vec::new()
            }
            Err(error) => {
                log::warn!("Failed to read the session: {error}");
                Vec::new()
            }
        }
    }

    /// The fact tables of the store this type opens for a session.
    ///
    /// # Errors
    ///
    /// When the database cannot be opened.
    pub async fn facts(&self) -> Result<super::settle::FactStore, MemoryError> {
        super::settle::FactStore::open(&self.rig)
            .await
            .map_err(MemoryError::from)
    }

    /// Writes `session_id`'s transcript rows through this type's fact tables.
    ///
    /// The rows are the fold of the session's conversation, which is what the
    /// settle writes for a settled turn: here they are rewritten for the
    /// conversation a sweep or an undo changed without a turn. A store that will
    /// not open leaves the rows as they were, and the reload's decode still draws
    /// the transcript.
    pub(crate) async fn record_transcript(&self, session_id: &str) {
        match self.facts().await {
            Ok(facts) => facts.record_transcript(session_id).await,
            Err(error) => log::warn!("Skipping the transcript write of '{session_id}': {error}"),
        }
    }

    // --- Cache ---

    /// The store of `session_id` when it is already open.
    fn open_store(&self, session_id: &str) -> Option<Arc<dyn rig_memory::Store>> {
        self.open_stores().stores.get(session_id).cloned()
    }

    /// Keep `store` as the open store of `session_id`, dropping the oldest when
    /// the bound is reached.
    fn keep_store(&self, session_id: &str, store: &Arc<dyn rig_memory::Store>) {
        let mut open = self.open_stores();
        open.stores
            .insert(session_id.to_string(), Arc::clone(store));
        open.order.push_back(session_id.to_string());
        while open.order.len() > OPEN_STORES {
            if let Some(oldest) = open.order.pop_front() {
                open.stores.remove(&oldest);
            }
        }
    }

    fn open_stores(&self) -> MutexGuard<'_, OpenStores> {
        self.rig_stores
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}
