mod args;
mod closure_evaluator;
mod closure_support;
pub mod command;
pub(crate) mod input;
mod permissions;
mod persona;
mod run_command;
mod runtime_build;
pub(crate) mod tool_defs;

pub use args::{extract_tool_timeout, extract_tools_from_call, session_flags};
pub use command::*;
pub use runtime_build::resolve_config;

#[cfg(test)]
#[path = "../../../test/command/agent/signature.rs"]
mod signature_test;

#[cfg(test)]
#[path = "../../../test/command/agent/config_resolution.rs"]
mod config_resolution_test;

#[cfg(test)]
#[path = "../../../test/command/agent/new_plugin_config.rs"]
mod new_plugin_config_test;

#[cfg(test)]
#[path = "../../../test/command/agent/session.rs"]
mod session_test;

#[cfg(test)]
#[path = "../../../test/command/agent/persona_model.rs"]
mod persona_model_test;

#[cfg(test)]
#[path = "../../../test/command/agent/helpers.rs"]
mod test_helpers;

#[cfg(test)]
#[path = "../../../test/command/agent/input.rs"]
mod input_test;

#[cfg(test)]
#[path = "../../../test/command/agent/args.rs"]
mod args_test;

#[cfg(test)]
#[path = "../../../test/command/agent/permissions.rs"]
mod permissions_test;

#[cfg(test)]
#[path = "../../../test/command/agent/tool_defs.rs"]
mod tool_defs_test;

#[cfg(test)]
#[path = "../../../test/command/agent/docs_contract.rs"]
mod docs_contract_test;

#[cfg(all(test, feature = "integration"))]
#[path = "../../../test/command/agent/run_command_wiring.rs"]
mod run_command_wiring_test;
