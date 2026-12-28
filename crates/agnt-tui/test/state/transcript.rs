//! Unit tests for the transcript store.
//!
//! The suite is split into topical sub-files. Shared imports and the helper
//! re-exports live here; each sub-file pulls them in with `use super::*;`.

// region:    --- Modules

#[path = "transcript/cap.rs"]
mod cap;

#[path = "transcript/eviction.rs"]
mod eviction;

#[path = "transcript/frame_plan.rs"]
mod frame_plan;

#[path = "transcript/memo.rs"]
mod memo;

#[path = "transcript/invalidation.rs"]
mod invalidation;

#[path = "transcript/hydration.rs"]
mod hydration;

#[path = "transcript/markdown.rs"]
mod markdown;

#[path = "transcript/push_entry.rs"]
mod push_entry;

#[path = "transcript/reasoning_collapse.rs"]
mod reasoning_collapse;

#[path = "transcript/reasoning_release.rs"]
mod reasoning_release;

#[path = "transcript/row_heads.rs"]
mod row_heads;

#[path = "transcript/shift_indices.rs"]
mod shift_indices;

#[path = "transcript/stream_fold.rs"]
mod stream_fold;

#[path = "transcript/support.rs"]
mod support;

#[path = "transcript/version.rs"]
mod version;

// The monolith resolved `super::<item>` against `crate::state`.
// Sub-files now resolve `super::` against this module root, so the shared
// fixtures are re-exported here.
use support::*;

// endregion: --- Modules
