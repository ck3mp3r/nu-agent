//! CLI dispatch: clap args → runtime construction → mode dispatch.

// region:    --- Modules

mod a2a;
mod acp;
mod agent;
mod agent_url_file;
mod config;
mod mode_policy;
mod permissions;
mod persona;
mod plugin_load;
mod utility;

pub use a2a::run_a2a;
pub use acp::run_acp;
pub use agent::run_agent;

pub(crate) use config::valid_clipboard_values;
pub(crate) use config::valid_theme_values;

// endregion: --- Modules
