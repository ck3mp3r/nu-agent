pub(crate) mod backend;
pub(crate) mod branch_watcher;
pub mod coordinator;
mod frame_timing;
pub mod layout;
mod panels;
pub(crate) mod qos;
pub(crate) mod render;
mod renderer;
mod session_picker;
mod status;
mod terminal;
pub(crate) use backend::LiveTerminalUi;
pub use backend::{
    AnsiTerminalBackend, RuntimeRunError, run_with_terminal_restore, run_with_terminal_restore_sync,
};
pub use coordinator::*;
pub use layout::*;
#[cfg(test)]
use panels::*;
pub use renderer::TuiRuntimeRenderer;
pub(crate) use status::format::SPINNER_CADENCE_MS;
pub(crate) use status::format::compact_token_count;
use status::help::*;
#[cfg(test)]
pub use terminal::CrosstermTerminalEvents;
#[cfg(test)]
pub use terminal::events_test::ScriptedTerminalEvents;
#[cfg(test)]
pub(crate) use terminal::events_test::map_crossterm_event_for_test;
pub(crate) use terminal::map_crossterm_event;
pub use terminal::{HybridTerminalEvents, InputSourceDiagnostics, TerminalEventSource};
pub use terminal::{TtyTerminalEvents, open_tty_reader};

#[cfg(test)]
#[path = "../../test/runtime/test.rs"]
pub(super) mod test;

#[cfg(test)]
#[path = "../../test/runtime/driver.rs"]
pub(super) mod test_driver;

#[cfg(test)]
#[path = "../../test/runtime/layout.rs"]
mod layout_test;

#[cfg(test)]
#[path = "../../test/runtime/panels.rs"]
mod panels_test;

#[cfg(test)]
#[path = "../../test/runtime/session_picker.rs"]
mod session_picker_test;

#[cfg(test)]
#[path = "../../test/runtime/alignment.rs"]
mod alignment_test;

#[cfg(test)]
#[path = "../../test/runtime/slash_round_trip.rs"]
mod slash_round_trip_test;

#[cfg(test)]
pub(crate) use status::help_test::*;
