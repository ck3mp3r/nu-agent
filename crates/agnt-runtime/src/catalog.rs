//! The picker catalogs: the personas a surface offers, the sessions it can
//! switch to, and the models it can serve.
//!
//! All three reads are stateless over handles a runtime already holds, so a
//! picker refresh is answered from here instead of through the worker: the
//! catalog fills while a turn runs.

use std::path::PathBuf;
use std::sync::Arc;

use agnt_kernel::ActiveModel;

use crate::config::models_cache::{ModelsCache, ModelsCacheError};
use crate::config::{AgentsConfig, PluginConfig};
use crate::protocol::persona::{FsPersonaResolver, PersonaLister, PersonaSummary};
use crate::protocol::picker::ModelPickerOption;
use crate::protocol::skills::DiscoverableSkill;
use crate::session::prefix::SessionsInCwd as _;
use crate::session::{CachedMemory, RigStoreConfig, SessionInfo};

// region:    --- Types

/// Reads the agent and session catalogs from the handles a runtime holds.
///
/// The reader owns every input its two reads need — the scan root, the persona
/// configuration, the session store handle, and the session the runtime is
/// attached to — so answering a picker needs no runtime and no worker turn.
#[derive(Clone)]
pub struct PickerCatalog {
    cwd: PathBuf,
    agents_dir: PathBuf,
    agents_config: AgentsConfig,
    memory: Arc<CachedMemory>,
    /// The session the runtime is attached to, which the listing omits.
    ///
    /// The listing omits it because the user is already there. The snapshot is
    /// built on the session the runtime starts in, and every confirmed switch
    /// moves the omission with it — the loop applies
    /// [`Self::with_current_session`] on the switch spine row, so a surface
    /// switch and a peer attach both keep it current.
    current_session: Option<String>,
    /// The configuration the runtime started on, which the model read derives
    /// its rows over.
    ///
    /// The provider blocks are the ones the session holds: a fresh read
    /// re-reads the models.dev cache, never the configuration file.
    startup_config: Option<Arc<PluginConfig>>,
    /// The models.dev cache file a model read re-opens.
    ///
    /// `None` keeps the snapshot the held configuration carries.
    models_cache_path: Option<PathBuf>,
}

/// Runtime capability: the reader that answers a picker refresh.
///
/// Defaults to a catalog with no scan root and no session store: its agent read
/// lists the enabled built-in personas alone, and its session read lists
/// nothing.
pub trait PickerCatalogSource {
    fn picker_catalog(&self) -> PickerCatalog {
        PickerCatalog::default()
    }
}

// endregion: --- Types

// region:    --- Froms

impl Default for PickerCatalog {
    fn default() -> Self {
        Self {
            cwd: PathBuf::new(),
            agents_dir: PathBuf::new(),
            agents_config: AgentsConfig::default(),
            memory: Arc::new(CachedMemory::new(RigStoreConfig::in_memory())),
            current_session: None,
            startup_config: None,
            models_cache_path: None,
        }
    }
}

// endregion: --- Froms

// region:    --- Constructors

impl PickerCatalog {
    /// A catalog rooted at `cwd`, reading the persona chain from `agents_dir`
    /// and the sessions from `memory`.
    pub(crate) fn new(
        cwd: PathBuf,
        agents_dir: PathBuf,
        agents_config: AgentsConfig,
        memory: Arc<CachedMemory>,
        current_session: Option<String>,
    ) -> Self {
        Self {
            cwd,
            agents_dir,
            agents_config,
            memory,
            current_session,
            startup_config: None,
            models_cache_path: None,
        }
    }

    /// The same catalog with its working directory replaced.
    ///
    /// The session listing is CWD-scoped: a caller that names a working
    /// directory lists the sessions that belong to it.
    pub(crate) fn with_cwd(mut self, cwd: impl Into<PathBuf>) -> Self {
        self.cwd = cwd.into();
        self
    }

    /// The same catalog with the session its listing omits replaced.
    ///
    /// The snapshot is built when the loop starts, but the runtime moves to
    /// another session mid-loop: without this the picker hides the session the
    /// user just left and offers the one they are already in.
    pub(crate) fn with_current_session(mut self, current: Option<String>) -> Self {
        self.current_session = current;
        self
    }

    /// The same catalog with the configuration its model read derives over.
    pub(crate) fn with_startup_config(mut self, config: Option<Arc<PluginConfig>>) -> Self {
        self.startup_config = config;
        self
    }

    /// The same catalog with the models.dev cache file its model read
    /// re-opens.
    pub(crate) fn with_models_cache_path(mut self, path: Option<PathBuf>) -> Self {
        self.models_cache_path = path;
        self
    }
}

// endregion: --- Constructors

// region:    --- Read

impl PickerCatalog {
    /// The model catalog: the held provider blocks joined with a fresh read of
    /// the models.dev cache, so a model the file gained or re-priced since
    /// startup is listed as the file has it now.
    ///
    /// Only the cache is re-read: a provider block stays the one the session
    /// holds, so the read never adds a provider the configuration does not
    /// declare. A file that is missing keeps the last known-good catalog in
    /// silence; one that cannot be read or parsed keeps it and logs a warning.
    /// A catalog with no configuration behind it lists nothing.
    pub fn list_models(&self) -> Vec<ModelPickerOption> {
        let Some(config) = self.startup_config.as_deref() else {
            return Vec::new();
        };
        let fresh =
            self.models_cache_path
                .as_deref()
                .and_then(|path| match ModelsCache::load_from(path) {
                    Ok(cache) => Some(cache),
                    Err(ModelsCacheError::NotFound(_)) => None,
                    Err(error) => {
                        log::warn!(
                            "failed to load the models cache for the picker refresh: {error}"
                        );
                        None
                    }
                });
        let mut config = config.clone();
        // The clone carries the held snapshot, so only a fresh read replaces it.
        if let Some(cache) = fresh {
            config.models_cache = Some(cache);
        }
        config.model_picker_catalog_with(&ActiveModel::new(""), config.models_cache.as_ref())
    }

    /// The agent catalog: a fresh persona scan of the cwd chain and the persona
    /// directory, so a persona added or deleted since startup is listed.
    pub(crate) fn list_agents(&self) -> Vec<PersonaSummary> {
        let resolver = FsPersonaResolver::new(
            self.cwd.clone(),
            self.agents_dir.clone(),
            self.agents_config.clone(),
        );
        resolver.list_available()
    }

    /// The skill catalog: a fresh discovery scan of this catalog's working
    /// directory chain and the home skills root, so a skill added or removed
    /// since startup is listed as the disk has it now.
    pub fn list_skills(&self) -> Vec<DiscoverableSkill> {
        crate::protocol::skills::discover_skill_catalog_for_cwd(&self.cwd)
    }

    /// The session catalog for this catalog's working directory.
    ///
    /// A session with no messages is not usable: a model switch writes its
    /// state records before the first turn, so it would otherwise list as an
    /// empty, untitled session. The current session is where the user already
    /// is, so it is not offered as a target.
    pub(crate) async fn list_sessions(&self) -> Result<Vec<SessionInfo>, String> {
        let ids = self
            .memory
            .session_ids()
            .await
            .map_err(|e| format!("Failed to list sessions: {e}"))?;
        let current = self.current_session.as_deref();
        // One facts read serves the whole listing: the agent column is the last
        // recorded turn's. A session whose facts cannot be read shows a blank
        // cell rather than a guessed one.
        let facts = match self.memory.facts().await {
            Ok(facts) => Some(facts),
            Err(error) => {
                log::warn!("failed to open the session fact tables for the listing: {error}");
                None
            }
        };
        let mut sessions = Vec::new();
        for id in ids {
            if current == Some(id.as_str()) {
                continue;
            }
            let Ok(store) = self.memory.rig_store(&id).await else {
                // One unreadable session must not hide the others.
                log::warn!("failed to open the session store of '{id}'");
                continue;
            };
            let read = crate::session::blocking::on_pool(move || {
                Ok::<rig_memory::SessionMeta, core::convert::Infallible>(
                    rig_memory::SessionMeta::read(&*store).unwrap_or_default(),
                )
            })
            .await;
            let meta = match read {
                Ok(Ok(meta)) => meta,
                Ok(Err(cannot_happen)) => match cannot_happen {},
                Err(error) => {
                    log::warn!("failed to read the session listing of '{id}': {error}");
                    continue;
                }
            };
            if meta.messages == 0 {
                continue;
            }
            // The recorded change instant, or nothing: an unknown stamp shows a
            // blank cell, never the wall clock.
            let last_active = match meta.updated {
                0 => None,
                ms => chrono::DateTime::from_timestamp_millis(ms as i64),
            };
            let agent = match facts.as_ref() {
                Some(facts) => facts.last_turn_agent(&id).await.unwrap_or_else(|error| {
                    log::warn!("failed to read the last turn of '{id}': {error}");
                    None
                }),
                None => None,
            };
            sessions.push(SessionInfo {
                id,
                message_count: meta.messages,
                last_active,
                title: (!meta.title.is_empty()).then_some(meta.title),
                agent,
            });
        }
        Ok(sessions.in_cwd(&self.cwd))
    }
}

// endregion: --- Read
