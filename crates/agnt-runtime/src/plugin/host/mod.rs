//! The host-only bridges: the Decls a plugin script calls to reach host state
//! it does not own.
//!
//! A plugin is Nushell, so it already has data, files and network through the
//! engine's own command families. What it cannot have is nu-agent's state — the
//! log sink, the resolved configuration, a child process the session's cancel
//! flag can actually reach. Each of those is one Decl here, and the engine
//! registers them beside its own surface ([`crate::plugin::engine`]).
//!
//! Each Decl is a [`Command`](nu_protocol::engine::Command) whose `run` reads the
//! host service the engine captured when the session was built. The registered
//! name is data — `log`, `agent-config`, `exec` — and the trait method stays
//! `run()`. No nushell type crosses back into the host: a bridge answers a
//! `Value` the script computes with, and nothing else.
//!
//! Configuration is read-only by construction. There is no setter Decl, the
//! host services hold the config behind an `Arc`, and the Decl answers only the
//! settings named in the record it builds — the provider blocks, the vault and
//! the raw `[permissions]` table are not among them.
//!
//! The shell-out Decl is the one bridge that owns a process. It spawns through
//! the platform shell in its own process group, polls under a wall-clock
//! deadline, and reads the session's interrupt flag between polls, so a
//! cancelled turn kills the whole group instead of leaving a child behind. The
//! pattern mirrors the `nu` builtin tool (`crate::tools::handler::nu`), adapted
//! to a synchronous `Command::run`: there is no runtime task to drop, so the
//! poll loop is the kill's only trigger.

// region:    --- Modules

mod config;
mod display;
mod exec;
mod log;

use std::path::PathBuf;
use std::sync::Arc;

use nu_protocol::engine::StateWorkingSet;
use nu_protocol::shell_error::generic::GenericError;
use nu_protocol::{ShellError, Span};

use crate::config::PluginConfig;

use self::config::AgentConfigDecl;
use self::exec::ExecDecl;
use self::log::LogDecl;
pub(crate) use self::log::{HostLog, LogSink};

pub use self::display::DisplayContext;

// endregion: --- Modules

// region:    --- Types

/// What the host bridges answer with: the resolved configuration, read-only, the
/// display context the surface keeps current, and the persona directory the
/// session spawns personas from.
///
/// The engine captures one of these per session and hands it to every host
/// Decl. It is cheap to clone, so the session's Decls share one config and one
/// display context.
#[derive(Clone, Default)]
pub struct HostServices {
    config: Arc<PluginConfig>,
    display: DisplayContext,
    /// The session's resolved persona directory
    /// ([`Paths::agents_dir`](crate::config::Paths::agents_dir)), which is what
    /// `agent-config personas` answers from.
    agents_dir: PathBuf,
}

// endregion: --- Types

// region:    --- HostServices

impl HostServices {
    /// Host services over `config`, the resolved plugin configuration, `display`,
    /// the context the surface keeps current, and `agents_dir`, the session's
    /// resolved persona directory.
    pub fn new(
        config: PluginConfig,
        display: DisplayContext,
        agents_dir: impl Into<PathBuf>,
    ) -> Self {
        Self {
            config: Arc::new(config),
            display,
            agents_dir: agents_dir.into(),
        }
    }

    /// Register the host's Decls in `working_set`, with `sink` as the destination
    /// of the lines a script logs.
    ///
    /// Called after the engine's own surface, so a host Decl owns its name
    /// outright: the session has no other `exec` to fall back to.
    pub(crate) fn register<S: LogSink>(&self, working_set: &mut StateWorkingSet, sink: S) {
        working_set.add_decl(Box::new(LogDecl::new(sink)));
        working_set.add_decl(Box::new(AgentConfigDecl {
            config: Arc::clone(&self.config),
            display: self.display.clone(),
            agents_dir: self.agents_dir.clone(),
        }));
        working_set.add_decl(Box::new(ExecDecl));
    }
}

// endregion: --- HostServices

// region:    --- Support

/// A bridge error the script can read.
///
/// [`ShellError`] is 192 bytes, which trips `result_large_err` on every bridge;
/// boxing it here keeps each `Result` pointer-sized.
fn failure(span: Span, message: String) -> Box<ShellError> {
    Box::new(GenericError::new("plugin host bridge", message, span).into())
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/plugin/host.rs"]
mod host_test;

#[cfg(test)]
#[path = "../../../test/plugin/host/display.rs"]
mod host_display_test;

#[cfg(test)]
#[path = "../../../test/plugin/host/config.rs"]
mod host_config_test;

#[cfg(all(test, feature = "integration"))]
#[path = "../../../test/plugin/host/exec.rs"]
mod host_exec_test;

// endregion: --- Tests
