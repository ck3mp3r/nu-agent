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
//! they are integration only. Every one of them drives Nushell plugin scripts:
//! the fixtures are `mod.nu`, and the Lua backend's fixtures are not ported yet,
//! so all of them stay gated on the `plugin-nu` backend.

// region:    --- Modules

#[cfg(all(test, feature = "plugin-nu"))]
#[path = "fixtures.rs"]
mod fixtures;

#[cfg(all(test, feature = "plugin-nu"))]
#[path = "preview_replay.rs"]
mod preview_replay;

#[cfg(all(test, feature = "plugin-nu", feature = "integration"))]
#[path = "harness.rs"]
mod harness;

#[cfg(all(test, feature = "plugin-nu", feature = "integration"))]
#[path = "journey.rs"]
mod journey;

#[cfg(all(test, feature = "plugin-nu", feature = "integration"))]
#[path = "turn_scoped.rs"]
mod turn_scoped;

#[cfg(all(test, feature = "plugin-nu", feature = "integration"))]
#[path = "seam.rs"]
mod seam;

// endregion: --- Modules

#[cfg(all(test, feature = "plugin-nu"))]
type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;
