//! The Lua scripting backend's engine.
//!
//! A build with `plugin-lua` and without `plugin-nu` selects this module as the
//! session's script engine. The engine reads a plugin's declaration by running its
//! `init.lua` once, and evaluates the commands and handlers the script defines on
//! a Lua state of its own per call, with the host's bridges registered in it.

// region:    --- Modules

mod bridges;
mod declarations;
mod engine;
mod script;

pub(crate) use engine::LuaEngine;

// endregion: --- Modules

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/plugin/lua.rs"]
mod lua_test;

#[cfg(test)]
#[path = "../../../test/plugin/lua/support.rs"]
mod support;

#[cfg(test)]
#[path = "../../../test/plugin/lua/eval.rs"]
mod eval_test;

#[cfg(test)]
#[path = "../../../test/plugin/lua/lifecycle.rs"]
mod lifecycle_test;

#[cfg(test)]
#[path = "../../../test/plugin/lua/host.rs"]
mod host_test;

#[cfg(test)]
#[path = "../../../test/plugin/lua/terminal_report.rs"]
mod terminal_report_test;

#[cfg(test)]
#[path = "../../../test/plugin/lua/mermaid.rs"]
mod mermaid_test;

#[cfg(all(test, feature = "integration"))]
#[path = "../../../test/plugin/lua/exec.rs"]
mod exec_test;

// endregion: --- Tests
