//! The verdict `update` returns: what the loop must do next, as data.
//!
//! An effect is a description, never an action. `update` answers with one of
//! these and the executor is the only thing that performs it, which is the whole
//! guarantee: the state machine is a table test, and every byte that reaches the
//! terminal or the bus passes through one function.

use agnt_kernel::PermissionRecord;
use agnt_runtime::orchestrator::events::UiRequest;

use super::model::McpToggle;
use super::msg::TurnRequest;
use super::selector::SelectorKind;

// region:    --- Types

/// What the loop must do after a message.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Effect {
    /// The message changed the model and needs nothing from the world.
    #[default]
    None,
    /// Run the turn `request` names; its report arrives as a posting.
    RunTurn(TurnRequest),
    /// Stop the turn the loop started.
    ///
    /// The request is cooperative: the turn's own bracket closes it, and its report
    /// still arrives as a posting — which is what unlocks the line and drains the
    /// queue waiting behind it. The cancel channel is the mode's, so what leaves
    /// here is the request alone and no signal travels with the state machine.
    CancelTurn,
    /// Publish the decision the loop chose and close the gate.
    ///
    /// The record is boxed because it is the widest thing any effect carries and
    /// every other arm would pay its size.
    SettleGate(Box<PermissionRecord>),
    /// Put the terminal in raw mode, once per loop life.
    EnableRaw,
    /// Give the terminal back, once per loop life.
    RestoreRaw,
    /// The loop is over.
    Quit,
    /// The loop chose a row; the executor performs what the row asks.
    ///
    /// The selection carries the row's own label, so the executor reads the same
    /// string the user saw and no second vocabulary sits between the two. Every
    /// pool's confirm is performed — a switch reaches the mode, and a palette
    /// command reaches it as the command line the mode serves.
    ///
    /// A typed submission is the same pipe: a command given an argument leaves the
    /// palette as the switch its argument names, and a line no row covers leaves as
    /// the command line the mode serves.
    Select(Selection),
    /// Toggle one MCP server, as the `/mcp` panel's press asked.
    ///
    /// The runtime holds the capability, so the loop states the request and the mode
    /// performs it: the refreshed table comes back as the panel's next read, and a
    /// refusal as the row that says why nothing moved.
    ToggleMcp(McpToggle),
    /// The loop chose a row that opens another pool: the kind's picker opens next.
    ///
    /// The effect is the command-into-message pipe the loop is built on: the
    /// executor hands the loop back the message its own choice asked for, so the
    /// open arm has one reader and one writer.
    Open(SelectorKind),
}

/// A submission the loop answered: the pool it came from and what it writes back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Selection {
    /// The pool the submission came from: the one that confirmed the row, or the
    /// palette a typed line left.
    pub(crate) kind: SelectorKind,
    /// The row's own label — or, for a typed line, the line itself — except for a
    /// launcher action, whose label is the action's words and whose line is the command
    /// it serves: the identity the surface hands over.
    pub(crate) label: String,
}

/// What a confirmed selection asks the surface for.
///
/// The answer is total, so no confirmation is dropped for want of an arm: a pool
/// either names a runtime request, names the theme the session paints in, or names
/// a slash command the mode serves — and a panel press names the server it toggles.
///
/// The palette's rows are the runtime's slash protocol, so a confirmed command
/// leaves as the line the user saw and the mode parses it: which class a command
/// belongs to — dispatched, printed, opened, or refused — is the one boundary
/// parse's answer, and no consumer re-derives it from a rendered label.
#[derive(Clone)]
pub enum SelectionAsk {
    /// Apply the runtime request the submission's pool names.
    Switch(UiRequest),
    /// Apply the theme the submission names.
    ///
    /// The name is the row's label, which is the canonical spelling: the mode
    /// resolves it, persists it, and answers with the theme now active.
    Theme { name: String },
    /// Serve the slash command the submission names.
    ///
    /// The text is the command line as the user wrote it — the row's label or
    /// the typed line itself — so the mode reads exactly what was submitted.
    Command { text: String },
    /// Toggle one MCP server: the server the `/mcp` panel highlighted, and the state
    /// the press asked for.
    McpToggle { name: String, enable: bool },
}

/// Whether the loop keeps running after an effect executed.
///
/// The answer is the executor's, not the message's: `Quit` is the only effect
/// that ends the loop, and stating it as a return keeps the host's loop a
/// `while` over one call site instead of a second decision table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LoopFlow {
    Continue,
    Stop,
}

// endregion: --- Types

// region:    --- Methods

impl Selection {
    /// What this confirmed row asks the surface for.
    pub(crate) fn ask(&self) -> SelectionAsk {
        match self.kind {
            SelectorKind::Model | SelectorKind::ModelLevel => {
                SelectionAsk::Switch(UiRequest::SwitchModel {
                    spec: self.label.clone(),
                })
            }
            SelectorKind::Agent => SelectionAsk::Switch(UiRequest::SwitchAgent {
                name: self.label.clone(),
            }),
            SelectorKind::Session => SelectionAsk::Switch(UiRequest::SwitchSession {
                id: self.label.clone(),
            }),
            // The theme is the surface's own state, not the runtime's: the mode
            // persists it and rebuilds the ink, and no worker command runs for it.
            SelectorKind::Theme => SelectionAsk::Theme {
                name: self.label.clone(),
            },
            SelectorKind::Palette | SelectorKind::Launcher => SelectionAsk::Command {
                text: self.label.clone(),
            },
        }
    }
}

// endregion: --- Methods
