//! Runtime test suite: preamble assembly, permissions, provider dispatch,
//! compaction policy, tool visibility, MCP state, memory, persona,
//! multi-agent state, accessors, and DynModel<Completion> construction.
//!
//! The suite is split into topical sub-files. Shared imports, the `Result`
//! alias, and the `test_memory_state` helper live here; each sub-file pulls
//! them in with `use super::*;`.

use super::*;

// region:    --- Modules

#[path = "runtime/accessors.rs"]
mod accessors;
#[path = "runtime/compaction_slot.rs"]
mod compaction_slot;
#[path = "runtime/compaction_vendor.rs"]
mod compaction_vendor;
#[path = "runtime/depth.rs"]
mod depth;
#[cfg(all(test, feature = "integration"))]
#[path = "runtime/depth_gated.rs"]
mod depth_gated;
#[path = "runtime/gate_channels.rs"]
mod gate_channels;
#[path = "runtime/harness.rs"]
mod harness;
#[path = "runtime/lifecycle.rs"]
mod lifecycle;
#[cfg(all(test, feature = "plugin-nu"))]
#[path = "runtime/lifecycle_dispatch.rs"]
mod lifecycle_dispatch;
#[path = "runtime/mcp.rs"]
mod mcp;
#[path = "runtime/mcp_attach.rs"]
mod mcp_attach;
#[path = "runtime/memory.rs"]
mod memory;
#[path = "runtime/multi_agent.rs"]
mod multi_agent;
#[path = "runtime/permissions.rs"]
mod permissions;
#[path = "runtime/persona.rs"]
mod persona;
#[path = "runtime/preamble.rs"]
mod preamble;
#[path = "runtime/provider.rs"]
mod provider;
#[path = "runtime/rescan_agents.rs"]
mod rescan_agents;
#[path = "runtime/session_lists.rs"]
mod session_lists;

#[path = "runtime/session_publish.rs"]
mod session_publish;

#[path = "runtime/session_usage.rs"]
mod session_usage;
#[path = "runtime/switch_budget.rs"]
mod switch_budget;
#[cfg(all(test, feature = "integration"))]
#[path = "runtime/switch_compaction.rs"]
mod switch_compaction;
#[path = "runtime/switch_context_gate.rs"]
mod switch_context_gate;
#[path = "runtime/switch_events.rs"]
mod switch_events;
#[path = "runtime/switch_latency.rs"]
mod switch_latency;
#[path = "runtime/switch_support.rs"]
mod switch_support;
#[path = "runtime/switching.rs"]
mod switching;
#[path = "runtime/tool_facts.rs"]
mod tool_facts;
#[path = "runtime/tools.rs"]
mod tools;
#[path = "runtime/turn.rs"]
mod turn;
#[path = "runtime/uncompact_gate.rs"]
mod uncompact_gate;
#[cfg(all(test, feature = "integration"))]
#[path = "runtime/wiremock.rs"]
mod wiremock_tests;

// endregion: --- Modules

use crate::conversation::providers::ClientCacheKey;
use crate::types::{ToolDefinition, ToolName};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// Build a `MemoryState` over an in-memory rig store (no compaction —
/// `CachedMemory` used directly) so tests never invoke a real LLM.
fn test_memory_state() -> crate::conversation::state::memory::MemoryState {
    crate::conversation::state::memory::MemoryState::new(crate::session::RigStoreConfig::in_memory())
}
