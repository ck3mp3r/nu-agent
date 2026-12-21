//! The plugin host: the scripts a session loads, and the declarations they make.
//!
//! A plugin is one `.nu` script. The host reads a script's declaration once, when
//! the session starts, and keeps the resulting manifest; every seam downstream —
//! tool registration, the prompt filter, the lifecycle notifications — reads that
//! manifest and never the script again.

// region:    --- Modules

pub mod declaration;
pub(crate) mod discovery;
pub mod engine;
pub mod events;
pub mod host;
mod json;
mod loader;
pub mod observer;
pub(crate) mod on_prompt;
mod preview;

pub use engine::EmbeddedEngine;
pub use host::{DisplayContext, HostServices};
pub(crate) use loader::plugin_name;
pub(crate) use loader::spawn_plugin_load;
pub use loader::{
    PluginHost, PluginLoadSignal, PluginLoadSource, PluginLoadTarget, settle_plugin_load,
};
pub use observer::{PLUGIN_DRAIN_TIMEOUT, SessionObserver};
pub(crate) use preview::PluginPreviews;
pub use preview::{PendingPreview, PreviewRefresher};

// endregion: --- Modules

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

#[cfg(test)]
#[path = "../../test/plugin/preview_refresh.rs"]
mod preview_refresh_test;

// endregion: --- Tests
