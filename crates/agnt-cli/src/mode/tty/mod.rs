//! The TTY execution mode for the `agent` CLI: one turn's transcript painted
//! on its writer.
//!
//! The view is the TUI's transcript drawn as text — the same message blocks, the
//! same one-card-per-call, the same reasoning rail, the same planner spacing — so
//! a run without a full screen still reads as the session the TUI shows. The
//! fold and the paint live in `agnt_tty::transcript_view`; this module owns the
//! turn, the drain it folds from, and the frame's one write.

// region:    --- Modules

mod dispatch;
mod input;
mod lifecycle;
mod support;
mod turn;

pub(crate) use self::input::TtyModeOptions;
pub(super) use self::input::TurnInput;
pub(super) use self::lifecycle::open_tty_lifecycle;
pub(crate) use self::lifecycle::run_tty_mode;
pub(super) use self::support::{content_columns, next_task_cancel, request_cancel};
pub(super) use self::turn::{Drawer, drain_turn};

// endregion: --- Modules
