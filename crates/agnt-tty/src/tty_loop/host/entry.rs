//! The host's entry: one call wires the mode's hands to the loop and runs the cycle
//! until the terminal is given back.

// region:    --- Modules

use std::io::Write;

use agnt_kernel::PermissionRecord;

use crate::tty_loop::LoopSurface;
use crate::tty_loop::effect::Effect;
use crate::tty_loop::executor::{
    ChannelCancels, ChannelGates, ChannelLog, ClosureTurns, EffectExecutor, SelectionSink,
};
use crate::tty_loop::msg::{LoopMsg, LoopPosting, TurnRequest};
use crate::tty_loop::raw::TerminalRawMode;
use crate::tty_loop::reader::{LoopReader, TerminalSource};
use crate::tty_loop::report::SwitchReport;

use super::LoopHost;

// endregion: --- Modules

// region:    --- Functions

/// Run the interactive loop on this terminal until it quits.
///
/// `turns` is the mode's hand for the turn the loop runs: the start it hands a
/// turn request to, and the channel it asks for a cancel on. The loop never awaits
/// a turn, so a gate that opens mid-turn still reaches `update`, and a cancel the
/// loop asks for is published by the mode while the turn runs. The report travels
/// one way only — the mode posts it on `postings` — so nothing is delivered twice.
///
/// The two gate ends are plain channels, so the loop knows nothing of the bus:
/// an ask the runtime published arrives on the pair's first end, and the
/// decision the user chose leaves on its second for the mode to publish. The
/// `selections` is the same shape in the other direction: a confirmed row leaves
/// as what it asks for — the runtime request a picker pool's row names, or the
/// command line a palette row names — and the answer it produces arrives on
/// `switches` (the identity now active, or the reason nothing became active) or on
/// `postings` (the rows a command answered with), so the loop paints an outcome it
/// never learned how to produce.
///
/// `catalogs` is what the mode read from the runtime it holds — the model list
/// the config resolved, the persona summaries, and the session listing — in the
/// order `PickerPools` names them. The three ride one parameter for the same
/// reason as the gate pair.
///
/// `postings` is what the mode hands the loop beside keys: the frame of a turn it
/// ran beside the loop, and the rows a command answered with. The loop paints
/// each as it arrives, in the order the mode posted them.
pub fn run_tty_loop<W, F, S>(
    writer: W,
    turns: (F, std::sync::mpsc::Sender<()>),
    gates: (
        std::sync::mpsc::Receiver<PermissionRecord>,
        std::sync::mpsc::Sender<PermissionRecord>,
    ),
    selections: S,
    switches: std::sync::mpsc::Receiver<SwitchReport>,
    postings: std::sync::mpsc::Receiver<LoopPosting>,
    surface: LoopSurface,
) -> Result<(), String>
where
    W: Write,
    F: Fn(TurnRequest) + Send + Sync + 'static,
    S: SelectionSink,
{
    let (start_turn, cancels) = turns;
    let (gate_asks, gate_answers) = gates;
    let (messages, inbox) = std::sync::mpsc::channel::<LoopMsg>();
    forward(gate_asks, messages.clone(), "tty-loop-gate", |record| {
        LoopMsg::Gate(Box::new(record))
    })?;
    forward(
        switches,
        messages.clone(),
        "tty-loop-switch",
        LoopMsg::SwitchApplied,
    )?;
    forward(
        postings,
        messages.clone(),
        "tty-loop-post",
        LoopPosting::into_msg,
    )?;

    let log = ChannelLog::new(messages.clone());
    let reader = LoopReader::new(TerminalSource, log.clone()).spawn()?;
    let mut executor = EffectExecutor::new(
        log,
        ClosureTurns::new(start_turn),
        ChannelGates::new(gate_answers),
        TerminalRawMode,
        selections,
        ChannelCancels::new(cancels),
    );

    executor.execute(Effect::EnableRaw);
    let mut host = LoopHost::new(writer, inbox, surface);
    let outcome = host.run(|effect| executor.execute(effect));
    executor.execute(Effect::RestoreRaw);

    // The reader blocks in a terminal read the user may never satisfy; dropping
    // the handle detaches the thread, which is what a surface living until the
    // process does wants.
    drop(reader);
    outcome
}

// endregion: --- Functions

// region:    --- Functions: support

/// Move one mode-side channel onto the loop's message channel.
///
/// The loop reads one channel, so every producer the mode owns reaches it the
/// same way: a forwarder thread per source, each datum turned into the loop's
/// vocabulary by `to_msg`. A closed source ends its forwarder, and a closed loop
/// ends it too — nothing is left to paint.
fn forward<T>(
    source: std::sync::mpsc::Receiver<T>,
    messages: std::sync::mpsc::Sender<LoopMsg>,
    thread_name: &str,
    to_msg: impl Fn(T) -> LoopMsg + Send + 'static,
) -> Result<(), String>
where
    T: Send + 'static,
{
    std::thread::Builder::new()
        .name(thread_name.to_string())
        .spawn(move || {
            while let Ok(datum) = source.recv() {
                if messages.send(to_msg(datum)).is_err() {
                    return;
                }
            }
        })
        .map(|_detached| ())
        .map_err(|err| format!("failed to spawn the {thread_name} forwarder: {err}"))
}

// endregion: --- Functions: support
