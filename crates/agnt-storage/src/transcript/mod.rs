//! The transcript record: one persisted row of a session's transcript, and the
//! identity it derives from its own content.
//!
//! The store owns the transcript fold (D19). The kernel's stream records are the
//! fold's input; this record is its output, so the persisted shape does not move
//! when the kernel's record vocabulary does: no field here names an `agnt-kernel`
//! symbol. The projection back — a session's rows as the record log it was folded
//! from — is the one rehydration read the reload consumes.
//!
//! The record carries data only. How a row is drawn — the call line, the
//! sections, the mark of a call that produced no result — is the drawer's
//! derivation from these fields, never a field here.

// region:    --- Modules

mod fold;
mod identity;
mod record;
mod rehydrate;

pub use fold::TranscriptFold;
pub use identity::TranscriptId;
pub use record::{TranscriptRecord, TranscriptRow, TranscriptStamp};
pub use rehydrate::TranscriptRehydrate;

// endregion: --- Modules

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/transcript.rs"]
mod transcript_test;

// endregion: --- Tests
