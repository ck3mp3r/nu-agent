//! Plugin test suite: the fixture contract and the end-to-end journey.
//!
//! The suite is declared from `conversation::runtime` because the harness
//! hand-constructs `AgentRuntime` to inject the plugin host, and those fields
//! are private to the runtime module. The files themselves live in
//! `test/plugin/`.
//!
//! `fixtures` runs in the fast unit suite: it reads the scenario configs and
//! the scripts they declare, and needs no plugin engine. `harness`, `journey`,
//! `turn_scoped` and `seam` assemble a real runtime over a real plugin host, so
//! they are integration only.

// region:    --- Modules

#[path = "fixtures.rs"]
mod fixtures;

#[path = "preview_replay.rs"]
mod preview_replay;

#[cfg(all(test, feature = "integration"))]
#[path = "harness.rs"]
mod harness;

#[cfg(all(test, feature = "integration"))]
#[path = "journey.rs"]
mod journey;

#[cfg(all(test, feature = "integration"))]
#[path = "turn_scoped.rs"]
mod turn_scoped;

#[cfg(all(test, feature = "integration"))]
#[path = "seam.rs"]
mod seam;

// endregion: --- Modules

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;
