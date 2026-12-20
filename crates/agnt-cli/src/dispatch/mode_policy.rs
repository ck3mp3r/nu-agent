//! The CLI's per-mode policy: what a mode's rows carry, what its tool surface
//! offers, and which entry points serve it.
//!
//! `AgentMode` belongs to the runtime; every decision here is the CLI's, so the
//! decisions are a crate-local trait implemented for it — the orphan-legal seam,
//! static at every call site.

use agnt_runtime::conversation::mode_logic::AgentMode;
use agnt_runtime::tools::authz::ToolVisibility;
use agnt_tty::policy::{ContentTier, Verbosity};

use crate::error::{Error, Result};

// region:    --- ModePolicy

/// The policy the CLI derives from the mode `--mode` selected.
pub(crate) trait ModePolicy {
    /// The content tier this mode draws at `verbosity`.
    fn content_tier(self, verbosity: Verbosity) -> ContentTier;

    /// The tool surface this mode offers the model.
    fn tool_visibility(self) -> ToolVisibility;

    /// Refuse a mode the local `agent` entry point does not serve.
    fn ensure_local_entry_served(self) -> Result<()>;

    /// Refuse a mode the `agent a2a` entry point does not serve.
    fn ensure_a2a_entry_served(self) -> Result<()>;

    /// Refuse a mode whose surface this process cannot host.
    fn ensure_surface_served(self, has_terminal: bool) -> Result<()>;
}

impl ModePolicy for AgentMode {
    /// The interactive surfaces sit at the last rung at every verbosity: their
    /// rows are a transcript a reader scrolls, so nothing is withheld from them.
    /// The headless log climbs one rung per `-v` — its default is the signal set
    /// alone, `-v 1` adds the call summaries and the turn's token total, and
    /// `-v 2` adds the bodies.
    fn content_tier(self, verbosity: Verbosity) -> ContentTier {
        match self {
            Self::Tui | Self::Tty => ContentTier::Bodies,
            Self::Headless => match verbosity {
                Verbosity::Quiet | Verbosity::Normal => ContentTier::Signals,
                Verbosity::Verbose => ContentTier::Calls,
                Verbosity::VeryVerbose | Verbosity::Trace => ContentTier::Bodies,
            },
        }
    }

    /// Headless has no one to answer a permission card, so a call it could not
    /// authorise on the spot would only spend a turn to be denied: it offers
    /// `allow` rules alone. The interactive modes keep every rule but `deny`, so
    /// an `ask` tool stays visible and approvable.
    fn tool_visibility(self) -> ToolVisibility {
        match self {
            Self::Tui | Self::Tty => ToolVisibility::DenyExcluded,
            Self::Headless => ToolVisibility::AllowOnly,
        }
    }

    /// The headless mode is the A2A standing log: it stands on the A2A lanes the
    /// local entry point never opens, so a local run of it can only fail. The
    /// refusal names the entry point that does serve it.
    fn ensure_local_entry_served(self) -> Result<()> {
        match self {
            Self::Headless => Err(Error::Custom(
                "headless mode serves the A2A standing log; run `agent a2a --mode headless`"
                    .to_string(),
            )),
            Self::Tui => Ok(()),
            #[cfg(feature = "tty")]
            Self::Tty => Ok(()),
            #[cfg(not(feature = "tty"))]
            Self::Tty => Err(tty_refusal()),
        }
    }

    /// Every mode this entry point serves is served: headless is the standing
    /// log, TUI is the interactive screen, and TTY hosts the prompt loop over the
    /// same bridged lanes. Each of them consumes the peer lanes this subcommand
    /// opens, so none is refused.
    fn ensure_a2a_entry_served(self) -> Result<()> {
        match self {
            Self::Tui | Self::Headless => Ok(()),
            #[cfg(feature = "tty")]
            Self::Tty => Ok(()),
            #[cfg(not(feature = "tty"))]
            Self::Tty => Err(tty_refusal()),
        }
    }

    /// The TTY arm hosts the prompt loop, which reads keys from the terminal, and
    /// the A2A subcommand takes no prompt to fall back to: a run without a
    /// terminal to read keys from has nothing to host. The refusal names the mode
    /// that needs no terminal. Only TTY is checked — headless reads no keys, and
    /// the TUI's own surface decision is not this entry point's.
    fn ensure_surface_served(self, has_terminal: bool) -> Result<()> {
        match self {
            Self::Tty if !has_terminal => Err(Error::Custom(
                "`agent a2a --mode tty` hosts the prompt loop and needs a terminal to read keys; \
                 run it in one, or use --mode headless"
                    .to_string(),
            )),
            Self::Tty | Self::Tui | Self::Headless => Ok(()),
        }
    }
}

// endregion: --- ModePolicy

// region:    --- Support

/// The one refusal for a build without the `tty` surface.
#[cfg(not(feature = "tty"))]
fn tty_refusal() -> Error {
    // The message names the feature and the exact build command.
    Error::Custom(
        "this build has no tty surface; rebuild with the cargo feature `tty` (cargo build -p agnt-cli --features tty)"
            .to_string(),
    )
}

// endregion: --- Support

// region:    --- Tests

#[cfg(all(test, not(feature = "tty")))]
#[path = "../../test/dispatch/mode_policy.rs"]
mod mode_policy_test;

// endregion: --- Tests
