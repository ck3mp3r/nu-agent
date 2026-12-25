//! The plugin host: the scripts a session loads, and the declarations they make.
//!
//! A plugin is one `.nu` script. The host reads a script's declaration once, when
//! the session starts, and keeps the resulting manifest; every seam downstream —
//! tool registration, the prompt filter, the lifecycle notifications — reads that
//! manifest and never the script again.

// region:    --- Modules

use std::sync::Arc;

pub mod declaration;
pub(crate) mod discovery;
pub mod engine;
pub mod events;
mod exec_core;
pub mod host;
#[cfg(feature = "plugin-nu")]
mod json;
mod loader;
#[cfg(all(feature = "plugin-lua", not(feature = "plugin-nu")))]
pub(crate) mod lua;
pub mod observer;
pub(crate) mod on_prompt;
mod preview;

pub(crate) use loader::plugin_name;
pub(crate) use loader::spawn_plugin_load;
pub use loader::{
    PluginHost, PluginLoadSignal, PluginLoadSource, PluginLoadTarget, settle_plugin_load,
};
pub use observer::{PLUGIN_DRAIN_TIMEOUT, SessionObserver};
pub(crate) use preview::PluginPreviews;
pub use preview::{PendingPreview, PreviewRefresher};

pub use host::{DisplayContext, HostServices};

use crate::tools::closure::ClosureEvaluator;

// endregion: --- Modules

// region:    --- Backend

// Exactly one scripting backend compiles into a build. Enabling both, or
// neither, fails here with the rule instead of a missing-type error deeper in
// the module.
#[cfg(all(feature = "plugin-nu", feature = "plugin-lua"))]
::core::compile_error!("enable exactly one scripting backend: plugin-nu or plugin-lua, not both");

#[cfg(not(any(feature = "plugin-nu", feature = "plugin-lua")))]
::core::compile_error!("enable exactly one scripting backend: plugin-nu or plugin-lua, not none");

/// The scripting backend the session's plugins evaluate on: the Nushell engine
/// under `plugin-nu`, and the Lua backend's engine under `plugin-lua`.
///
/// One alias, chosen by the feature set, so the loader and every seam that holds
/// an engine compile unchanged against whichever backend is built in. A crate
/// names no backend type: [`default_engine`] is the one construction point.
#[cfg(feature = "plugin-nu")]
pub(crate) type PluginEngine = engine::EmbeddedEngine;

/// The scripting backend the session's plugins evaluate on, under the Lua
/// backend. See the `plugin-nu` arm for the shape.
#[cfg(all(feature = "plugin-lua", not(feature = "plugin-nu")))]
pub(crate) type PluginEngine = lua::LuaEngine;

/// Build the session's script engine over `cwd`, reading `host`, and answer
/// the evaluator handle the runtime's tools consult.
///
/// The one construction point every composition root calls: the backend is
/// chosen at build time by the feature set, never at runtime, so a build
/// carries exactly one engine and no consumer names one. The handle is the
/// runtime's own evaluator boundary, so no backend type reaches a signature.
///
/// # Errors
///
/// Returns [`engine::EngineError`] when the engine's command surface cannot be
/// committed to the session's state.
pub fn default_engine(
    cwd: impl Into<std::path::PathBuf>,
    host: HostServices,
) -> Result<Arc<dyn ClosureEvaluator>, engine::EngineError> {
    Ok(Arc::new(PluginEngine::new(cwd, host)?))
}

// endregion: --- Backend

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/plugin/declaration.rs"]
mod declaration_test;

#[cfg(test)]
#[path = "../../test/plugin/declaration/commands.rs"]
mod declaration_commands_test;

#[cfg(test)]
#[path = "../../test/plugin/declaration/preview.rs"]
mod declaration_preview_test;

#[cfg(test)]
#[path = "../../test/plugin/declaration/redraw.rs"]
mod declaration_redraw_test;

#[cfg(test)]
#[path = "../../test/plugin/docs_contract.rs"]
mod docs_contract_test;

#[cfg(all(test, feature = "plugin-nu"))]
#[path = "../../test/plugin/preview_refresh.rs"]
mod preview_refresh_test;

// endregion: --- Tests
