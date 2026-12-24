//! What the mode is handed: the presentation it paints with, and the facts one
//! turn runs with.

use agnt_tty::policy::UiPolicy;

// region:    --- Types

/// The TTY surface's presentation, bundled to keep the mode entry under the
/// clippy argument-count limit.
///
/// The mode takes a copy for the session's life: a theme the user confirms moves
/// this value, and every later frame folds at the theme it names.
#[derive(Clone, Copy)]
pub(crate) struct TtyModeOptions {
    pub ui_policy: UiPolicy,
    /// Whether stderr is a terminal: the whole colour and live-row decision.
    pub is_terminal: bool,
    pub theme_name: agnt_render::ThemeName,
}

/// What one turn runs with, beside the runtime and the surface it draws on.
///
/// A turn the user submitted and a turn the mode runs for a peer differ in these
/// facts alone: the prompt, the context slot the model reads beside it, and the
/// external task the spine bracket names.
#[derive(Default)]
pub(crate) struct TurnInput {
    /// The server's task-cancel channel, held for the turn that runs for a peer.
    pub task_cancel_rx: Option<tokio::sync::mpsc::UnboundedReceiver<String>>,
    /// The external task this turn runs for, or `None` for a submitted prompt.
    pub task_id: Option<String>,
    /// What the user submitted, or what the peer's prompt text derived.
    pub prompt: String,
    /// The completion's own payload, handed to the turn's context slot.
    pub context: Option<String>,
}

// endregion: --- Types
