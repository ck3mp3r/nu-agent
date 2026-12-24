//! The embedded Nushell engine: one session's `EngineState`, the command
//! surface a plugin script may call, and the eval bridge onto the blocking pool.
//!
//! A plugin is Nushell, not a subset of it: the engine registers the real
//! command families — core data, filesystem, network — so a script that reaches
//! for `open`, `where`, `each`, `from json` or `http get` finds the command it
//! would find in nushell itself.
//!
//! What the engine does not register matters as much as what it does. `exec`
//! is the host's own Decl ([`crate::plugin::host`]): the session inherits the
//! host's managed spawn, not nushell's process-replacing one, so the session's
//! cancel flag reaches every child a plugin starts. `exit`, the job family,
//! `start`, `watch`, the clipboard, input and index families own processes and
//! terminals a plugin has no business owning: none of them is named in
//! `register_surface`, so none of them exists
//! in a session's state. The one process family registered is `run-external`,
//! which `^binary` compiles to.
//!
//! Per-session isolation is by construction. One engine owns one `EngineState`
//! and one `Stack`, so a session's declarations, variables and env are its own.
//! `$env.X = …` lands in that `Stack`; the host process environment is never
//! touched.
//!
//! A session's env starts as a copy of the host process environment, the way
//! nushell's own startup converts it, so a plugin reads the same markers the host
//! shell exports. The copy is one way: what a plugin writes never reaches the
//! host. The cwd lands as `$env.PWD` on that stack and on the engine state
//! alike: the stack serves `cd`, `open`, `ls`, `^binary`, the state serves `http`.
//!
//! Evaluation is synchronous, because nushell's is. [`EmbeddedEngine::eval_script`]
//! is the host's async face on it: it moves the sync eval onto the blocking pool
//! ([`on_pool`](crate::session::blocking::on_pool)), so no runtime thread ever
//! parks inside a plugin script.
//!
//! Cancellation is the session's own flag. The engine checks it at the start of
//! every top-level pipeline, which is the command boundary the engine owns;
//! nushell checks it at its own loop and call boundaries.

// region:    --- Modules

mod bootstrap;
mod declarations;
mod error;
mod eval;
mod gate;
mod session;
mod support;
mod surface;

use std::sync::Arc;

use self::session::SessionEngine;

pub use self::error::{EngineError, Result};
pub(crate) use self::gate::{EvalClass, ToolGate};
use self::support::lock;

// endregion: --- Modules

// region:    --- Types

/// A session's Nushell: its own declarations, variables and env, in-process.
///
/// Cheap to clone: every clone reaches the same session state, which is what a
/// host wants when it hands one engine to more than one seam.
#[derive(Clone)]
pub struct EmbeddedEngine {
    session: Arc<SessionEngine>,
}

// endregion: --- Types

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/plugin/engine/support.rs"]
mod engine_test_support;

#[cfg(test)]
#[path = "../../../test/plugin/engine/cancel.rs"]
mod cancel_test;

#[cfg(test)]
#[path = "../../../test/plugin/engine/closure.rs"]
mod closure_test;

#[cfg(test)]
#[path = "../../../test/plugin/engine/complete.rs"]
mod complete_test;

#[cfg(test)]
#[path = "../../../test/plugin/engine/declarations.rs"]
mod declarations_test;

#[cfg(test)]
#[path = "../../../test/plugin/engine/env.rs"]
mod env_test;

#[cfg(test)]
#[path = "../../../test/plugin/engine/load.rs"]
mod load_test;

#[cfg(test)]
#[path = "../../../test/plugin/engine/pool.rs"]
mod pool_test;

#[cfg(test)]
#[path = "../../../test/plugin/engine/preview.rs"]
mod preview_test;

#[cfg(test)]
#[path = "../../../test/plugin/engine/run_external.rs"]
mod run_external_test;

#[cfg(test)]
#[path = "../../../test/plugin/engine/surface.rs"]
mod surface_test;

#[cfg(all(test, feature = "integration"))]
#[path = "../../../test/plugin/engine_integration.rs"]
mod engine_integration_test;

// endregion: --- Tests
