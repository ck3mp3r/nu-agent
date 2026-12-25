//! Permission resolver test suite.
//!
//! The suite is split into topical sub-files. Shared imports and the helper
//! re-exports live here; each sub-file pulls them in with `use super::*;`.

// region:    --- Modules

#[path = "permission_resolver/cancel.rs"]
mod cancel;

#[path = "permission_resolver/channel.rs"]
mod channel;

#[path = "permission_resolver/deny_reason.rs"]
mod deny_reason;

#[path = "permission_resolver/interactive_basic.rs"]
mod interactive_basic;

#[path = "permission_resolver/policy.rs"]
mod policy;

#[path = "permission_resolver/permission_auto_resolved.rs"]
mod permission_auto_resolved;

#[path = "permission_resolver/permission_request_cancelled.rs"]
mod permission_request_cancelled;

#[cfg(all(test, feature = "plugin-nu"))]
#[path = "permission_resolver/plugin_preview.rs"]
mod plugin_preview;

#[cfg(all(test, feature = "plugin-nu"))]
#[path = "permission_resolver/plugin_preview_cancel.rs"]
mod plugin_preview_cancel;

#[path = "permission_resolver/pre_authorize.rs"]
mod pre_authorize;

#[path = "permission_resolver/session_grants.rs"]
mod session_grants;

#[path = "permission_resolver/spawned_gate.rs"]
mod spawned_gate;

#[path = "permission_resolver/submitted.rs"]
mod submitted;

#[path = "permission_resolver/support.rs"]
mod support;

#[path = "permission_resolver/timeout.rs"]
mod timeout;

// endregion: --- Modules

// The monolith resolved `super::<item>` against `crate::hook::permission_resolver`.
// Sub-files now resolve `super::` against this module root, so the shared
// fixtures are re-exported here.
use support::*;

// The chain suite submits decisions through the same helper.
pub(crate) use support::submit_decision;

use super::*;
