pub mod block_on;
pub mod command;
pub mod plugin;

pub(crate) mod error;
pub(crate) mod view;

pub use plugin::AgentPlugin;

#[cfg(test)]
#[path = "../test/plugin.rs"]
mod plugin_test;
