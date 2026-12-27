//! The surface's fold: every bus datum and every surface input, reduced into
//! [`AppState`](crate::state::AppState).
//!
//! The fold is split by concern: `fold` carries the contract and the entry
//! point, `records` the record and control vocabulary, `keys` the key lane and
//! its keymaps, `submit` the submit and picker-accept lanes, and `support` the
//! actions the lanes call.

// region:    --- Modules

mod fold;
mod keys;
mod labels;
mod records;
mod submit;
mod support;

pub use fold::{Fold, RenderInput};

pub(crate) use labels::{
    narration_kind_label, narration_payload_bytes, record_kind_label, record_payload_bytes,
};

pub(crate) use records::prompt_facts;

pub(crate) use support::VISUAL_REQUIRES_TRANSCRIPT_FOCUS_STATUS;

#[cfg(test)]
pub(crate) use support::{ESC_ABORT_CONFIRM_STATUS, ESC_CANCEL_PENDING_STATUS, ESC_SETTLED_STATUS};

// endregion: --- Modules
