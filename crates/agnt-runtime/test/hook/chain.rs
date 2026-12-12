//! Hook chain test suite.
//!
//! The suite is split into topical sub-files. Shared imports and the helper
//! re-exports live here; each sub-file pulls them in with `use super::*;`.

// region:    --- Modules

#[path = "chain/cancel_dispatch.rs"]
mod cancel_dispatch;

#[path = "chain/compaction/test.rs"]
mod compaction;

#[path = "chain/cost/test.rs"]
mod cost;

#[path = "chain/deny_dispatch.rs"]
mod deny_dispatch;

#[path = "chain/inference_chunks.rs"]
mod inference_chunks;

#[path = "chain/narration.rs"]
mod narration;

#[path = "chain/reasoning.rs"]
mod reasoning;

#[path = "chain/output_repetition.rs"]
mod output_repetition;

#[path = "chain/outcome_face.rs"]
mod outcome_face;

#[path = "chain/permission_display.rs"]
mod permission_display;

#[path = "chain/skipped_dispatch.rs"]
mod skipped_dispatch;

#[path = "chain/support.rs"]
mod support;

#[path = "chain/turn_tools.rs"]
mod turn_tools;

// endregion: --- Modules

// The monolith resolved `super::<item>` against `crate::hook::chain`.
// Sub-files now resolve `super::` against this module root, so the shared
// fixtures are re-exported here.
use support::*;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::bus::Bus;
use crate::conversation::compaction::compactor::NuCompactor;
use crate::hook::chain::compaction::{CompactionPath, decide_compaction};
use crate::hook::chain::run_compaction;
use crate::hook::permission_resolver::{InteractivePermissionResolver, PolicyPermissionResolver};
use crate::llm::PricingSkip;
use crate::protocol::event::PermissionDecision as ProtocolPermissionDecision;
use crate::protocol::events::ToolCall;
use crate::session::CachedMemory;
use crate::session::tool_status::ToolStatus;
use crate::types::{Message, ToolName};
use agnt_kernel::CompactionSource;
use agnt_kernel::{ErrorRecord, PermissionRecord, SessionRecord, ToolOutcome, ToolRecord};
use futures::StreamExt;
use rig::test_utils::{MockCompletionModel, MockStreamEvent};
use tempfile::TempDir;

use super::*;
