//! Which session a run attaches to or creates, and the store it opens.

// region:    --- Modules

use std::path::PathBuf;
use std::sync::Arc;

use agnt_kernel::SessionRecord;

use super::read_records;
use crate::error::RuntimeError;
use crate::session::{RigStoreConfig, Session};

// endregion: --- Modules

// region:    --- Types

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionRequest {
    None,
    Attach(String),
    Create(String),
}

#[derive(Debug, Clone)]
pub struct SessionResolutionInput {
    /// Whether the run resolves a session of its own when no id is named.
    ///
    /// A session-resolving run attaches the id it was handed and creates one
    /// when it was handed none. A session-less run serves the caller's own
    /// context and holds no log of its own.
    pub resolves_session: bool,
    pub session_id: Option<String>,
    pub cwd: PathBuf,
}

#[derive(Debug, Clone)]
pub struct SessionResolution {
    pub final_session_id: Option<String>,
    pub session: Option<Session>,
    pub should_hydrate_transcript: bool,
    /// The session's transcript, as the record log a surface folds.
    pub initial_records: Vec<SessionRecord>,
}

pub trait SessionResolver {
    fn resolve(
        &self,
        input: SessionResolutionInput,
    ) -> impl std::future::Future<Output = Result<SessionResolution, RuntimeError>> + Send;
}

pub struct DefaultSessionResolver {
    rig: RigStoreConfig,
}

// endregion: --- Types

// region:    --- Constructors

impl DefaultSessionResolver {
    pub fn new(rig: RigStoreConfig) -> Self {
        Self { rig }
    }
}

// endregion: --- Constructors

// region:    --- Session

impl SessionResolver for DefaultSessionResolver {
    async fn resolve(
        &self,
        input: SessionResolutionInput,
    ) -> Result<SessionResolution, RuntimeError> {
        let prefix = crate::session::prefix::dir_prefix(&input.cwd);
        let request = resolve_session_request(input.resolves_session, input.session_id);
        let request = match request {
            SessionRequest::Attach(id) => SessionRequest::Attach(format!("{prefix}-{id}")),
            SessionRequest::Create(id) => SessionRequest::Create(format!("{prefix}-{id}")),
            SessionRequest::None => SessionRequest::None,
        };
        match request {
            SessionRequest::None => Ok(SessionResolution {
                final_session_id: None,
                session: None,
                should_hydrate_transcript: false,
                initial_records: Vec::new(),
            }),
            SessionRequest::Attach(id) => {
                let store = self.open(&id).await?;
                let existed_before_attach = holds(&store, &id).await?;
                let initial_records = if existed_before_attach {
                    read_records(&self.rig, &store, &id).await?
                } else {
                    Vec::new()
                };

                Ok(SessionResolution {
                    final_session_id: Some(id.clone()),
                    session: Some(Session::new(id)),
                    should_hydrate_transcript: !initial_records.is_empty(),
                    initial_records,
                })
            }
            SessionRequest::Create(id) => Ok(SessionResolution {
                final_session_id: Some(id.clone()),
                session: Some(Session::new(id)),
                should_hydrate_transcript: false,
                initial_records: Vec::new(),
            }),
        }
    }
}

impl DefaultSessionResolver {
    /// The rig-memory store of `session_id`.
    async fn open(&self, session_id: &str) -> Result<Arc<dyn rig_memory::Store>, RuntimeError> {
        self.rig.open(session_id).await.map_err(|e| {
            RuntimeError::Custom(format!("Failed to open session '{session_id}': {e}"))
        })
    }
}

// endregion: --- Session

// region:    --- Functions

pub fn generate_session_id() -> String {
    use chrono::Utc;
    let now = Utc::now();
    format!(
        "{}-{}",
        now.format("%Y%m%d-%H%M%S"),
        now.timestamp_subsec_micros()
    )
}

pub fn resolve_session_request(
    resolves_session: bool,
    session_id: Option<String>,
) -> SessionRequest {
    match (resolves_session, session_id) {
        // A session-resolving run's explicit session policy is centralized here:
        // always attempt to attach first (resolver handles load-then-create fallback).
        (true, Some(id)) => SessionRequest::Attach(id),
        (_, Some(id)) => SessionRequest::Create(id),
        (true, None) => SessionRequest::Create(generate_session_id()),
        (false, None) => SessionRequest::None,
    }
}

// endregion: --- Functions

// region:    --- Support

/// Whether `store` holds a log for `session_id`.
async fn holds(store: &Arc<dyn rig_memory::Store>, session_id: &str) -> Result<bool, RuntimeError> {
    let store = Arc::clone(store);
    let session = session_id.to_owned();
    let logs = crate::session::blocking::on_pool(move || store.logs())
        .await
        .map_err(|e| RuntimeError::Custom(format!("Failed to list session logs '{session}': {e}")))?
        .map_err(|e| {
            RuntimeError::Custom(format!("Failed to list session logs '{session}': {e}"))
        })?;
    Ok(logs.iter().any(|log| log == session_id))
}

// endregion: --- Support
