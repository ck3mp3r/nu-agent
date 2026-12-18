//! The runtime hook chain.
//!
//! Each concern (cancellation, sub-turn cap, doom loop, circuit breaker, history
//! snapshot) lives in its own module and has its own unit tests. `HookChain` owns
//! them as named fields and delegates to them in an explicit, readable order inside
//! the `AgentHook` impl.
//!
//! ## Adding a new concern
//!
//! 1. Create `new_concern.rs` plus its test under `test/hook/`.
//! 2. Add a named field on `HookChain`.
//! 3. Call the concern's method inside whichever event method needs it.
//! 4. Nothing else changes.

// region:    --- Modules

pub mod adapter;
pub mod agent_hook;
pub mod anchor_meter;
pub mod chain;
pub mod circuit_breaker_guard;
pub(crate) mod current_inference;
pub mod doom_loop;
pub mod history_snapshot;
pub mod output_repetition;
pub mod permission_resolver;
pub(crate) mod prompt_anchor;
pub(crate) mod reasoning_clock;
pub mod subturn_cap;
pub(crate) mod tool_clock;
pub mod turn_tools;
pub mod turn_usage;
pub mod unpriced_warnings;

pub use adapter::{ClosureToolAdapter, adapt_closures};
pub use agent_hook::{DoomLoopState, HookState, StopLedger, StoreLatch};
pub use anchor_meter::AnchorMeter;
pub use chain::HookChain;
pub(crate) use current_inference::CurrentInference;
pub(crate) use permission_resolver::ChannelGatePermissionResolver;
pub use permission_resolver::{
    AsyncPermissionResolver, GateChannels, InteractivePermissionResolver, PermissionDecision,
    PolicyPermissionResolver,
};
pub(crate) use prompt_anchor::{DispatchedPrompt, PromptAnchor};
pub use turn_tools::{TurnToolLog, TurnToolRecord};
pub use turn_usage::{TurnUsage, TurnUsageTotals};

// endregion: --- Modules
