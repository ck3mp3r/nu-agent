//! The execution-mode vocabulary the surfaces select from.
//!
//! The mode is chosen explicitly on the command line — `--mode <tui|tty|headless>`,
//! defaulting to `tui` — and is never inferred from the terminal state. The mode
//! names what the user asked for; whether the selected body can run is that
//! body's own precondition.

// region:    --- Types

/// How the agent runtime renders its output and what drives its turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentMode {
    /// Full-screen interactive terminal UI.
    Tui,
    /// Interactive plain-text prompt and renderer, in the user's terminal.
    Tty,
    /// Non-interactive standing log of A2A activity: the container form.
    Headless,
}

impl AgentMode {
    pub fn is_tui(self) -> bool {
        matches!(self, Self::Tui)
    }
}

// endregion: --- Types

// region:    --- Functions

/// Whether the caller should request terminal foreground ownership to receive SIGINT.
///
/// Both interactive modes own the terminal: TUI paints it full-screen and TTY
/// runs its prompt in it. Headless serves a standing log and asks for nothing.
pub fn should_enter_foreground(mode: AgentMode) -> bool {
    matches!(mode, AgentMode::Tui | AgentMode::Tty)
}

// endregion: --- Functions

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/conversation/mode_logic.rs"]
mod mode_logic_test;

// endregion: --- Tests
