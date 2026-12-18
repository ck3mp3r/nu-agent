//! The execution-mode vocabulary the surfaces select from.
//!
//! The mode is resolved from `--mode <tui|tty|headless>`, then `AGENT_MODE`, then
//! the `mode` key of config.toml, then the built-in `tui`, and is never inferred
//! from the terminal state. The mode names what the user asked for; whether the
//! selected body can run is that body's own precondition.

// region:    --- Modules

use serde::{Deserialize, Deserializer, Serialize, Serializer};

// endregion: --- Modules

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
    /// Every legal mode value, in the order an error lists them.
    pub(crate) const NAMES: [&'static str; 3] = ["tui", "tty", "headless"];

    pub fn is_tui(self) -> bool {
        matches!(self, Self::Tui)
    }

    /// Whether a run in this mode resolves a session of its own.
    ///
    /// Both terminal modes do: the TUI paints one session and the TTY writes its
    /// transcript to one, so a run that names no `--session` still creates an id
    /// and every turn persists. Headless serves A2A callers, each of whom brings
    /// its own context, so it stays session-less until one is named.
    pub fn resolves_session(self) -> bool {
        !matches!(self, Self::Headless)
    }

    /// The mode a `--mode`, `AGENT_MODE`, or config.toml `mode` value names.
    ///
    /// The one place that text is read: the flag parser, the environment read,
    /// and the config key's deserializer all call it.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "tui" => Some(Self::Tui),
            "tty" => Some(Self::Tty),
            "headless" => Some(Self::Headless),
            _ => None,
        }
    }

    /// The value this mode is written as.
    pub(crate) fn as_name(self) -> &'static str {
        match self {
            Self::Tui => "tui",
            Self::Tty => "tty",
            Self::Headless => "headless",
        }
    }

    /// The error naming a value no mode answers to.
    pub fn unknown_name(name: &str) -> String {
        format!(
            "unknown mode '{name}'; expected one of: {}",
            Self::NAMES.join(", ")
        )
    }
}

// endregion: --- Types

// region:    --- Froms

impl Serialize for AgentMode {
    fn serialize<S>(&self, serializer: S) -> core::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_name())
    }
}

impl<'de> Deserialize<'de> for AgentMode {
    fn deserialize<D>(deserializer: D) -> core::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        Self::from_name(&raw).ok_or_else(|| serde::de::Error::custom(Self::unknown_name(&raw)))
    }
}

// endregion: --- Froms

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
