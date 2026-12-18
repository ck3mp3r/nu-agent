//! The session resolver: which session a run attaches to, and what its transcript
//! reads as.
//!
//! The suite is split by responsibility. `resolve` decides which session to
//! attach or create and opens its store; `record` reads the session's transcript
//! back from the rows the store kept; `hydrate` decodes the entries into the
//! record log a surface folds.

// region:    --- Modules

mod hydrate;
mod record;
mod resolve;

#[cfg(test)]
pub(crate) use hydrate::CallFacts;
#[cfg(test)]
pub(crate) use hydrate::hydrate_single_message;
pub use hydrate::{StoredEntry, hydrate_transcript_records};
pub(crate) use record::read_records;
pub use resolve::{
    DefaultSessionResolver, SessionRequest, SessionResolution, SessionResolutionInput,
    SessionResolver, generate_session_id, resolve_session_request,
};

// endregion: --- Modules
