//! The Lua scripting backend's engine.
//!
//! A build with `plugin-lua` and without `plugin-nu` selects this module as the
//! session's script engine. The engine reads a plugin's declaration by building
//! one Lua state and running its `init.lua` into it once, and holds that state
//! resident: every evaluation of the commands and handlers the script defines
//! calls them on the resident state, with the host's bridges registered in it.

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

#[cfg(test)]
#[path = "../../../test/plugin/lua/teams.rs"]
mod teams_test;

#[cfg(test)]
#[path = "../../../test/plugin/lua/resident.rs"]
mod resident_test;

#[cfg(test)]
#[path = "../../../test/plugin/lua/package_path.rs"]
mod package_path_test;

#[cfg(test)]
#[path = "../../../test/plugin/lua/sandbox.rs"]
mod sandbox_test;

#[cfg(all(test, feature = "integration"))]
#[path = "../../../test/plugin/lua/exec.rs"]
mod exec_test;

// endregion: --- Tests
