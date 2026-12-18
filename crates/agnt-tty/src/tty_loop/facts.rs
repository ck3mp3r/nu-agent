//! The session's runtime facts, as the mode read them.
//!
//! The mode holds the runtime, so it is the one end that can read the numbers a
//! fact panel shows; what those numbers become on screen is the surface's. These
//! records therefore carry cells and never wording: the MCP census, the tool
//! count, and each plugin's disposition. Every row a user reads is a view's
//! derivation from them.

use agnt_kernel::bus::FactRecord;
use agnt_kernel::{PluginCapability, PluginCommandSummary};

use super::status::LoopStatus;

// region:    --- Types

/// The session's runtime facts, as the mode read them.
///
/// Every cell is a number the runtime already summed. The empty record is the
/// state before any read, and the views draw no row for a fact they do not hold.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct SessionFacts {
    /// The identity pair the session runs as.
    pub status: LoopStatus,
    /// How many MCP servers the config lists.
    pub mcp_configured: usize,
    /// How many of them are enabled for this session.
    pub mcp_enabled: usize,
    /// How many are enabled and not up: a connect that failed.
    pub mcp_failed: usize,
    /// The MCP tools the model can call.
    pub llm_visible_tools: usize,
}

/// One plugin the session's host reported: what it declares about itself, or the
/// failure that kept it from loading.
///
/// The variant is the disposition, so a drawer reads which one it holds instead
/// of re-deriving it from a flag, and the host's reason stays content beside it.
/// A loaded plugin carries the declarations its details pane lists; a skipped one
/// declares nothing, which is why its variant carries no field for them.
#[derive(Debug, Clone, PartialEq)]
pub enum PluginCell {
    /// The plugin runs: the version it declares, and the capabilities, tools, and
    /// commands the host registered for it.
    Loaded {
        name: String,
        version: String,
        capabilities: Vec<PluginCapability>,
        tools: Vec<String>,
        commands: Vec<PluginCommandSummary>,
    },
    /// The host skipped the plugin, and the failure that stopped it.
    Skipped { name: String, error: String },
}

// endregion: --- Types

// region:    --- Constructors

impl PluginCell {
    /// The cell this fact names, or `None` when the fact reports no plugin.
    ///
    /// The kernel's facts carry the disposition as the variant, so this is where
    /// the difference between a plugin that runs and one the host skipped is
    /// taken: everything downstream reads the cell's own variant and no flag.
    pub fn from_fact(fact: &FactRecord) -> Option<Self> {
        match fact {
            FactRecord::PluginLoaded {
                name,
                version,
                capabilities,
                tools,
                commands,
            } => Some(Self::Loaded {
                name: name.clone(),
                version: version.clone(),
                capabilities: capabilities.clone(),
                tools: tools.clone(),
                commands: commands.clone(),
            }),
            FactRecord::PluginSkipped { name, error } => Some(Self::Skipped {
                name: name.clone(),
                error: error.clone(),
            }),
            _ => None,
        }
    }
}

// endregion: --- Constructors

// region:    --- Accessors

impl PluginCell {
    /// The plugin this cell names.
    pub(crate) fn name(&self) -> &str {
        match self {
            Self::Loaded { name, .. } | Self::Skipped { name, .. } => name,
        }
    }
}

impl SessionFacts {
    /// The identity pair the session runs as.
    pub(crate) fn status(&self) -> &LoopStatus {
        &self.status
    }

    /// The MCP census, as the cells the runtime reported.
    pub(crate) fn mcp(&self) -> (usize, usize, usize) {
        (self.mcp_configured, self.mcp_enabled, self.mcp_failed)
    }

    pub(crate) fn llm_visible_tools(&self) -> usize {
        self.llm_visible_tools
    }
}

// endregion: --- Accessors
