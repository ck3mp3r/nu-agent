//! Unit tests for the CLI execution modes.
//!
//! The suite is split into topical sub-files. Shared imports and the `Result`
//! alias live here, the test doubles live in `support/`, and each sub-file
//! pulls both in with `use super::*;`.

// region:    --- Modules

#[path = "a2a.rs"]
mod a2a;

#[path = "a2a_log.rs"]
mod a2a_log;

#[path = "lifecycle.rs"]
mod lifecycle;

#[path = "single_turn.rs"]
mod single_turn;

#[cfg(feature = "tty")]
#[path = "slash.rs"]
mod slash;

#[path = "support/mod.rs"]
mod support;

#[cfg(feature = "tty")]
#[path = "theme.rs"]
mod theme;

#[cfg(feature = "tty")]
#[path = "tty.rs"]
mod tty;

#[cfg(feature = "tty")]
#[path = "tty_a2a.rs"]
mod tty_a2a;

#[cfg(feature = "tty")]
#[path = "tty_loop.rs"]
mod tty_loop;

// endregion: --- Modules

use super::*;

use agnt_a2a::{InMemoryTaskStore, Task, TaskState};
use agnt_runtime::bus::{AgentEvent, AgentTx, LifecycleEvent};
use nu_protocol::{Span, Value};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;
