//! The one place the loop's effects touch the world.
//!
//! `update` answers with an [`Effect`](super::Effect); this executor performs it.
//! Every dependency that would otherwise be an IO call inside `update` is a
//! trait this type holds, so the executor itself is a table test with no
//! terminal, no bus and no turn: the production wiring is the host's, and it is
//! the host that decides what a turn start or a gate settle really is.
//!
//! The facts the executor owns, and nothing else does:
//!
//! - `RunTurn` hands the turn request to the turn runner and returns. The turn
//!   runs beside the loop, never inside it: a gate that arrives while a turn is
//!   running has to reach `update`, and a loop awaiting a turn could not read
//!   it. What the turn settles into comes back as a posting, which is the
//!   command-into-message pipe the loop is built on.
//! - `EnableRaw`/`RestoreRaw` are once-per-life. The pair is idempotent, so a
//!   host that enables at startup and restores at teardown keeps one switch, and
//!   `Quit` restores before it stops: a terminal left in raw mode outlives the
//!   surface that put it there.
//! - `CancelTurn` is a request, not a stop. The turn's own bracket closes it on the
//!   one cooperative signal the mode publishes, and its report arrives as a posting
//!   like any other — so the line unlocks and the queue drains exactly as they do
//!   after a turn that ran to its own end.
//! - A rejected enable leaves the terminal cooked. The flag records what the
//!   terminal actually did, not what was asked for, so a failed enable is not
//!   followed by a restore of a mode that was never entered.
//! - A confirmed row is never dropped. A switch reaches the mode, and a palette
//!   command this mode cannot serve reaches the loop as the row that says so —
//!   a row the user confirmed that painted nothing would read as a line that
//!   cleared itself. A typed line leaves the same way: the switch its argument
//!   names, or the command the mode serves.
//! - `ToggleMcp` is the panel's press. The runtime holds the capability, so the effect
//!   leaves as the request alone and the mode answers: the refreshed table arrives as
//!   the panel's next read, and a refusal as the row that says why nothing moved.

use agnt_kernel::PermissionRecord;

use super::effect::{Effect, LoopFlow, Selection, SelectionAsk};
use super::msg::{LoopMsg, TurnRequest};
use super::raw::RawMode;

// region:    --- Types

/// The loop's channel, as an effect sees it.
///
/// The sink is a trait because the executor's messages are its only output: a
/// recording sink makes every arm a table test, and the production sink is the
/// channel the loop's `update` reads.
pub(crate) trait LoopMsgLog {
    /// Deliver `msg` to the loop; answers whether the loop is still listening.
    fn deliver(&self, msg: LoopMsg) -> bool;
}

/// Starts one turn of the session.
///
/// The seam exists because the turn's body is the mode host's: it needs the
/// runtime, the transcript drain and the gate wiring, and none of those belong
/// to the loop's state machine. The implementation starts the turn on its own
/// executor and hands its report back as a posting, so the turn runs beside the
/// loop rather than inside it.
pub trait TurnRunner {
    /// Start the turn `request` names on whichever executor the host owns.
    fn start_turn(&self, request: TurnRequest);
}

/// Stops the turn the loop started.
///
/// The seam exists because the cancel channel is the mode's: the loop asks, and
/// the mode publishes the one cooperative signal a running turn watches. The turn
/// closes itself on that signal, so the request needs no answer — its report
/// arrives on the postings path exactly as an uninterrupted turn's does.
pub(crate) trait TurnCanceller {
    /// Ask the mode to stop the running turn.
    fn request_cancel(&self);
}

/// Closes the open permission gate.
pub(crate) trait GateSettler {
    /// Publish the decision and close the gate.
    fn settle_permission(&self, record: PermissionRecord);
}

/// Applies what a confirmed submission asked for.
///
/// The seam exists because both answers are the mode's: a switch moves the model,
/// persona or session the runtime holds, and a command is served through the
/// runtime's own dispatcher. The request and the command text are the runtime's
/// own vocabulary, so what leaves here is exactly what is applied — no second
/// word for the same choice.
pub trait SelectionSink {
    /// Apply the runtime request a confirmed row names, or serve the slash command
    /// a confirmed palette row names.
    fn apply(&self, ask: SelectionAsk);
}

/// Performs the effects the loop returns.
pub(crate) struct EffectExecutor<L, T, G, R, S, C> {
    log: L,
    turns: T,
    gates: G,
    raw: R,
    selections: S,
    cancels: C,
    /// Whether the terminal is in raw mode because of this executor. What the
    /// terminal did, not what was asked of it.
    raw_enabled: bool,
}

/// The production sink: the loop's own channel.
#[derive(Debug, Clone)]
pub(crate) struct ChannelLog {
    tx: std::sync::mpsc::Sender<LoopMsg>,
}

/// The production turn runner: the mode's own turn start.
pub(crate) struct ClosureTurns<F> {
    start: F,
}

/// The production gate settler: the caller's decision channel.
pub(crate) struct ChannelGates {
    tx: std::sync::mpsc::Sender<PermissionRecord>,
}

/// The production canceller: the mode's own cancel channel.
#[derive(Debug, Clone)]
pub(crate) struct ChannelCancels {
    tx: std::sync::mpsc::Sender<()>,
}

// endregion: --- Types

// region:    --- Constructors

impl<L, T, G, R, S, C> EffectExecutor<L, T, G, R, S, C> {
    pub(crate) fn new(log: L, turns: T, gates: G, raw: R, selections: S, cancels: C) -> Self {
        Self {
            log,
            turns,
            gates,
            raw,
            selections,
            cancels,
            raw_enabled: false,
        }
    }
}

impl ChannelLog {
    /// A sink over the loop's message channel.
    pub(crate) fn new(tx: std::sync::mpsc::Sender<LoopMsg>) -> Self {
        Self { tx }
    }
}

impl<F> ClosureTurns<F> {
    /// A runner over the mode's turn start.
    pub(crate) fn new(start: F) -> Self {
        Self { start }
    }
}

impl ChannelGates {
    /// A settler over the caller's decision channel.
    pub(crate) fn new(tx: std::sync::mpsc::Sender<PermissionRecord>) -> Self {
        Self { tx }
    }
}

impl ChannelCancels {
    /// A canceller over the mode's cancel channel.
    pub(crate) fn new(tx: std::sync::mpsc::Sender<()>) -> Self {
        Self { tx }
    }
}

// endregion: --- Constructors

// region:    --- Methods

impl<L, T, G, R, S, C> EffectExecutor<L, T, G, R, S, C>
where
    L: LoopMsgLog,
    T: TurnRunner,
    G: GateSettler,
    R: RawMode,
    S: SelectionSink,
    C: TurnCanceller,
{
    /// Perform one effect and answer whether the loop keeps running.
    pub(crate) fn execute(&mut self, effect: Effect) -> LoopFlow {
        match effect {
            Effect::None => LoopFlow::Continue,
            Effect::Select(selection) => {
                self.apply_selection(selection);
                LoopFlow::Continue
            }
            Effect::ToggleMcp(toggle) => {
                self.selections.apply(SelectionAsk::McpToggle {
                    name: toggle.name,
                    enable: toggle.enable,
                });
                LoopFlow::Continue
            }
            Effect::Open(kind) => {
                self.log.deliver(LoopMsg::Open(kind));
                LoopFlow::Continue
            }
            Effect::RunTurn(request) => {
                self.turns.start_turn(request);
                LoopFlow::Continue
            }
            Effect::CancelTurn => {
                self.cancels.request_cancel();
                LoopFlow::Continue
            }
            Effect::SettleGate(record) => {
                self.gates.settle_permission(*record);
                LoopFlow::Continue
            }
            Effect::EnableRaw => {
                self.enable_raw();
                LoopFlow::Continue
            }
            Effect::RestoreRaw => {
                self.restore_raw();
                LoopFlow::Continue
            }
            Effect::Quit => {
                // The loop is over: the terminal goes back before the caller
                // gets to leave, so a Ctrl+C exit restores exactly as a clean
                // one does.
                self.restore_raw();
                LoopFlow::Stop
            }
        }
    }
}

// endregion: --- Methods

// region:    --- Support

impl<L, T, G, R, S, C> EffectExecutor<L, T, G, R, S, C>
where
    L: LoopMsgLog,
    S: SelectionSink,
{
    /// Apply a confirmed row: the request a pool's row names, or the command line
    /// a palette row names.
    fn apply_selection(&mut self, selection: Selection) {
        self.selections.apply(selection.ask());
    }
}

impl<L, T, G, R, S, C> EffectExecutor<L, T, G, R, S, C>
where
    R: RawMode,
{
    /// Put the terminal in raw mode, once.
    fn enable_raw(&mut self) {
        if self.raw_enabled {
            return;
        }
        match self.raw.enable() {
            Ok(()) => self.raw_enabled = true,
            Err(err) => log::warn!("the loop runs without raw mode: {err}"),
        }
    }

    /// Give the terminal back, once.
    ///
    /// A failed restore keeps the flag set: the terminal is still raw, so a
    /// later restore is the retry that can still fix it.
    fn restore_raw(&mut self) {
        if !self.raw_enabled {
            return;
        }
        match self.raw.restore() {
            Ok(()) => self.raw_enabled = false,
            Err(err) => log::warn!("failed to restore the terminal: {err}"),
        }
    }
}

// endregion: --- Support

// region:    --- Trait Implementations

impl LoopMsgLog for ChannelLog {
    fn deliver(&self, msg: LoopMsg) -> bool {
        self.tx.send(msg).is_ok()
    }
}

impl<F> TurnRunner for ClosureTurns<F>
where
    F: Fn(TurnRequest) + Send + Sync,
{
    fn start_turn(&self, request: TurnRequest) {
        (self.start)(request);
    }
}

impl GateSettler for ChannelGates {
    fn settle_permission(&self, record: PermissionRecord) {
        if self.tx.send(record).is_err() {
            log::warn!("the gate channel is closed: the answer reached no one");
        }
    }
}

impl TurnCanceller for ChannelCancels {
    fn request_cancel(&self) {
        if self.tx.send(()).is_err() {
            log::warn!("the mode is gone: the cancel request reached no one");
        }
    }
}

// endregion: --- Trait Implementations
