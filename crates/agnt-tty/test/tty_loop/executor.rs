use agnt_kernel::{PermissionDecision, PermissionRecord, RequestId};
use agnt_runtime::orchestrator::events::UiRequest;

use crate::tty_loop::effect::{Effect, LoopFlow, Selection, SelectionAsk};
use crate::tty_loop::executor::EffectExecutor;
use crate::tty_loop::model::McpToggle;
use crate::tty_loop::msg::{LoopMsg, TurnRequest};
use crate::tty_loop::selector::SelectorKind;

use super::support_executors::{
    RecordingCancels, RecordingGates, RecordingRawMode, RecordingSelections, RecordingTurns,
};
use super::support_log::RecordingLog;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The executor this suite drives: every seam is a recording double.
type Tested = EffectExecutor<
    RecordingLog,
    RecordingTurns,
    RecordingGates,
    RecordingRawMode,
    RecordingSelections,
    RecordingCancels,
>;

// region:    --- Fixtures

/// The decision the loop would settle: one record, minted where the gate's data
/// lives.
fn decided() -> PermissionRecord {
    PermissionRecord::Decided {
        request_id: RequestId::mint(),
        decision: PermissionDecision::AllowOnce,
        rule_identity: "edit:allow".to_string(),
    }
}

/// An executor over recording doubles, and the handles the assertions read.
fn executor() -> (
    Tested,
    RecordingLog,
    RecordingTurns,
    RecordingGates,
    RecordingRawMode,
    RecordingSelections,
    RecordingCancels,
) {
    let log = RecordingLog::new();
    let turns = RecordingTurns::default();
    let gates = RecordingGates::default();
    let raw = RecordingRawMode::healthy();
    let selections = RecordingSelections::default();
    let cancels = RecordingCancels::default();
    let executor = EffectExecutor::new(
        log.clone(),
        turns.clone(),
        gates.clone(),
        raw.clone(),
        selections.clone(),
        cancels.clone(),
    );
    (executor, log, turns, gates, raw, selections, cancels)
}

// endregion: --- Fixtures

// region:    --- Drivers

/// WHEN the loop answers `None`, THEN nothing is performed and the loop runs on.
#[test]
fn test_executor_none_performs_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let (mut executor, log, turns, gates, raw, _, _) = executor();

    // -- Exec
    let flow = executor.execute(Effect::None);

    // -- Check
    assert_eq!(flow, LoopFlow::Continue);
    assert!(log.msgs().is_empty(), "no message was resolved");
    assert!(turns.requests().is_empty(), "no turn was started");
    assert!(gates.settled().is_empty(), "no gate was settled");
    assert_eq!(
        raw.bracket(),
        (0, 0, 0, 0),
        "the terminal is not switched, and its cursor is not hidden"
    );
    Ok(())
}

/// WHEN the loop answers `RunTurn`, THEN the request reaches the turn runner as
/// it was accepted and nothing is delivered to the loop: the turn's report travels
/// the postings path alone.
#[test]
fn test_executor_run_turn_hands_the_request_to_the_runner() -> Result<()> {
    // -- Setup & Fixtures
    let (mut executor, log, turns, _, _, _, _) = executor();
    let request = TurnRequest {
        prompt: "what is this?".to_string(),
        stamps: agnt_kernel::PromptStamps {
            millis: None,
            model: Some("anthropic/x".to_string()),
            agent: Some("reviewer".to_string()),
        },
    };

    // -- Exec
    let flow = executor.execute(Effect::RunTurn(request.clone()));

    // -- Check
    assert_eq!(flow, LoopFlow::Continue, "the loop keeps reading keys");
    assert_eq!(
        turns.requests(),
        vec![request],
        "the prompt and the facts it was accepted with reach the turn"
    );
    assert!(
        log.msgs().is_empty(),
        "no settle channel exists: the report arrives as a posting"
    );
    Ok(())
}

/// WHEN the loop answers `CancelTurn`, THEN the mode is asked to stop the turn and
/// nothing else moves: no turn starts, no gate settles, and the loop keeps reading
/// keys while the cancelled turn winds down.
#[test]
fn test_executor_cancel_turn_asks_the_mode_for_the_cancel() -> Result<()> {
    // -- Setup & Fixtures
    let (mut executor, log, turns, gates, _, _, cancels) = executor();

    // -- Exec
    let flow = executor.execute(Effect::CancelTurn);

    // -- Check
    assert_eq!(flow, LoopFlow::Continue, "the loop keeps reading keys");
    assert_eq!(cancels.requests(), 1, "one request, one signal");
    assert!(turns.requests().is_empty(), "a cancel starts no turn");
    assert!(gates.settled().is_empty(), "a cancel settles no gate");
    assert!(
        log.msgs().is_empty(),
        "the turn's own report arrives as a posting, and it has not arrived yet"
    );
    Ok(())
}

/// WHEN the loop answers `SettleGate`, THEN the record the loop chose reaches the
/// gate and no message comes back: the decision is already the loop's.
#[test]
fn test_executor_settle_gate_publishes_the_decision() -> Result<()> {
    // -- Setup & Fixtures
    let (mut executor, log, _, gates, _, _, _) = executor();
    let record = decided();

    // -- Exec
    let flow = executor.execute(Effect::SettleGate(Box::new(record.clone())));

    // -- Check
    assert_eq!(flow, LoopFlow::Continue);
    assert_eq!(gates.settled(), vec![record]);
    assert!(log.msgs().is_empty(), "a settle resolves no message");
    Ok(())
}

/// WHEN the loop answers `Select` for a pool that switches, THEN the runtime
/// request the chosen row names reaches the mode.
#[test]
fn test_executor_select_applies_the_runtime_request() -> Result<()> {
    // -- Setup & Fixtures
    let (mut executor, log, _, _, _, selections, _) = executor();
    let chosen = Selection {
        kind: SelectorKind::ModelLevel,
        label: "anthropic/claude-sonnet-4#high".to_string(),
    };

    // -- Exec
    let flow = executor.execute(Effect::Select(chosen));

    // -- Check
    assert_eq!(flow, LoopFlow::Continue);
    let applied = selections.applied();
    assert_eq!(applied.len(), 1, "one row was confirmed with a switch");
    assert!(
        matches!(
            &applied[0],
            SelectionAsk::Switch(UiRequest::SwitchModel { spec })
                if spec == "anthropic/claude-sonnet-4#high"
        ),
        "the identity the user saw is the spec the switch applies"
    );
    assert!(log.msgs().is_empty(), "a switch resolves no message");
    Ok(())
}

/// WHEN the palette confirms a command, THEN the command line reaches the mode:
/// the mode is the one end that parses the runtime's grammar and serves the class
/// it reads, so a confirmed row never clears in silence.
#[test]
fn test_executor_select_hands_the_command_to_the_mode() -> Result<()> {
    // -- Setup & Fixtures
    let (mut executor, log, _, _, _, selections, _) = executor();

    // -- Exec
    let flow = executor.execute(Effect::Select(Selection {
        kind: SelectorKind::Palette,
        label: "/compact".to_string(),
    }));

    // -- Check
    assert_eq!(flow, LoopFlow::Continue);
    let applied = selections.applied();
    assert_eq!(applied.len(), 1, "the command was handed over once");
    assert!(
        matches!(
            &applied[0],
            SelectionAsk::Command { text } if text == "/compact"
        ),
        "the text the user saw is the text the mode parses"
    );
    assert!(
        log.msgs().is_empty(),
        "the loop states nothing: the answer is the mode's"
    );
    Ok(())
}

/// WHEN the loop answers `ToggleMcp`, THEN the server and the state the panel's press named
/// reach the mode: the runtime holds the capability, so the loop states the request only.
#[test]
fn test_executor_toggle_mcp_hands_the_press_to_the_mode() -> Result<()> {
    // -- Setup & Fixtures
    let (mut executor, log, _, _, _, selections, _) = executor();

    // -- Exec
    let flow = executor.execute(Effect::ToggleMcp(McpToggle {
        name: "playwright".to_string(),
        enable: false,
    }));

    // -- Check
    assert_eq!(flow, LoopFlow::Continue);
    let applied = selections.applied();
    assert_eq!(applied.len(), 1, "one press, one request");
    assert!(
        matches!(
            &applied[0],
            SelectionAsk::McpToggle { name, enable } if name == "playwright" && !enable
        ),
        "the server and the state the press named are what the mode performs"
    );
    assert!(
        log.msgs().is_empty(),
        "the answer is the mode's refreshed read"
    );
    Ok(())
}

/// WHEN the loop answers `Open`, THEN the message that opens the picker reaches the
/// loop: one arm reads the kind and one writer produces it.
#[test]
fn test_executor_open_hands_the_loop_its_own_message() -> Result<()> {
    // -- Setup & Fixtures
    let (mut executor, log, _, _, _, selections, _) = executor();

    // -- Exec
    let flow = executor.execute(Effect::Open(SelectorKind::Session));

    // -- Check
    assert_eq!(flow, LoopFlow::Continue);
    assert_eq!(log.msgs(), vec![LoopMsg::Open(SelectorKind::Session)]);
    assert!(selections.applied().is_empty(), "an open switches nothing");
    Ok(())
}

/// WHEN the raw-mode pair is executed, THEN each half is performed exactly once
/// however many times the loop asks for it, and the cursor travels with it.
#[test]
fn test_executor_raw_mode_pair_is_once_per_life() -> Result<()> {
    // -- Setup & Fixtures
    let (mut executor, _, _, _, raw, _, _) = executor();

    // -- Exec
    executor.execute(Effect::EnableRaw);
    executor.execute(Effect::EnableRaw);
    executor.execute(Effect::RestoreRaw);
    executor.execute(Effect::RestoreRaw);

    // -- Check
    assert_eq!(raw.enables(), 1, "raw mode is entered once");
    assert_eq!(raw.hides(), 1, "and the cursor goes with it, once");
    assert_eq!(raw.shows(), 1, "the cursor comes back once");
    assert_eq!(raw.restores(), 1, "and the mode is given back once");
    Ok(())
}

/// WHEN a restore arrives before anything was enabled, THEN the terminal is left
/// alone: there is no mode to give back.
#[test]
fn test_executor_restore_without_enable_touches_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let (mut executor, _, _, _, raw, _, _) = executor();

    // -- Exec
    executor.execute(Effect::RestoreRaw);

    // -- Check
    assert_eq!(
        raw.bracket(),
        (0, 0, 0, 0),
        "a cooked terminal stays cooked, and keeps its cursor"
    );
    Ok(())
}

/// WHEN the enable fails, THEN the terminal is recorded as cooked and the loop
/// still runs: a surface without raw mode is worse than no surface.
#[test]
fn test_executor_failed_enable_leaks_no_restore() -> Result<()> {
    // -- Setup & Fixtures
    let log = RecordingLog::new();
    let raw = RecordingRawMode::failing_enable();
    let mut executor = EffectExecutor::new(
        log,
        RecordingTurns::default(),
        RecordingGates::default(),
        raw.clone(),
        RecordingSelections::default(),
        RecordingCancels::default(),
    );

    // -- Exec
    let flow = executor.execute(Effect::EnableRaw);
    executor.execute(Effect::RestoreRaw);

    // -- Check
    assert_eq!(flow, LoopFlow::Continue, "a refused terminal is not fatal");
    assert_eq!(
        raw.bracket(),
        (0, 0, 0, 0),
        "a switch that never took hid no cursor, so none is shown back"
    );
    Ok(())
}

/// WHEN the restore fails, THEN the next restore is the retry that can still fix
/// it: the terminal is still raw until it says otherwise.
#[test]
fn test_executor_failed_restore_keeps_the_retry() -> Result<()> {
    // -- Setup & Fixtures
    let log = RecordingLog::new();
    let raw = RecordingRawMode::failing_restore();
    let mut executor = EffectExecutor::new(
        log,
        RecordingTurns::default(),
        RecordingGates::default(),
        raw.clone(),
        RecordingSelections::default(),
        RecordingCancels::default(),
    );
    executor.execute(Effect::EnableRaw);

    // -- Exec
    executor.execute(Effect::RestoreRaw);
    executor.execute(Effect::RestoreRaw);

    // -- Check
    assert_eq!(
        raw.bracket(),
        (1, 1, 0, 0),
        "the double refuses both attempts, so the flag stays set and the cursor stays hidden"
    );
    Ok(())
}

/// WHEN the loop answers `Quit`, THEN the terminal goes back before the loop
/// stops — a Ctrl+C exit must leave the shell usable.
#[test]
fn test_executor_quit_restores_the_terminal_and_stops() -> Result<()> {
    // -- Setup & Fixtures
    let (mut executor, _, _, _, raw, _, _) = executor();
    executor.execute(Effect::EnableRaw);

    // -- Exec
    let flow = executor.execute(Effect::Quit);
    executor.execute(Effect::RestoreRaw);

    // -- Check
    assert_eq!(flow, LoopFlow::Stop, "quit is the loop's own end");
    assert_eq!(
        raw.bracket(),
        (1, 1, 1, 1),
        "the terminal was given back once, its cursor with it"
    );
    Ok(())
}

// endregion: --- Drivers
