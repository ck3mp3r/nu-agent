//! The state root's private constants: the quit confirmation window.

use std::time::Duration;

/// How long an armed Ctrl-C quit confirmation stays valid. Production keeps
/// the 5 s default; tests set
/// [`AppState::quit_confirm_window`](crate::state::AppState::quit_confirm_window)
/// directly.
pub(crate) const QUIT_CONFIRM_WINDOW: Duration = Duration::from_secs(5);
