//! The TTY run's row set: the transcript a single turn paints, the loop's own
//! turns, and the headless log's rows that must never appear in either.

use std::io::Write;

use super::*;

use crate::mode::tty_loop::{LoopRun, ModeHand, PickerCatalogs, StartTurn};
use agnt_runtime::orchestrator::events::UiRequest;
use agnt_runtime::protocol::events::PermissionRecord;
use agnt_tty::{LoopPosting, SelectionAsk, SelectionSink, SwitchReport, TurnReport, TurnRequest};

use super::support::*;

// region:    --- Fixtures

/// A loop script: it asks for the turns a terminal user would, and hands each
/// turn's report back to the test.
struct ScriptedLoop {
    prompts: Vec<String>,
    /// Where each settled frame reaches the test.
    outcomes: std::sync::mpsc::Sender<TurnReport>,
}

impl<W: Write> LoopRun<W> for ScriptedLoop {
    fn run<T>(
        &self,
        _writer: W,
        start_turn: T,
        _gates: (
            std::sync::mpsc::Receiver<PermissionRecord>,
            std::sync::mpsc::Sender<PermissionRecord>,
        ),
        hand: ModeHand,
        _catalogs: PickerCatalogs,
    ) -> core::result::Result<(), String>
    where
        T: StartTurn + Send + Sync + 'static,
    {
        for prompt in &self.prompts {
            start_turn.start_turn(turn_request(prompt));
            let outcome = next_report(&hand.postings)?;
            self.outcomes
                .send(outcome)
                .map_err(|_| "the test dropped its end".to_string())?;
        }
        Ok(())
    }
}

// endregion:    --- Fixtures

// region:    --- Deferral

/// What the mode applied once the turn the loop asked for finished, in the order it
/// applied them.
struct Applied {
    switches: Vec<SwitchReport>,
    postings: Vec<LoopPosting>,
}

/// A loop script that submits three deferrable selections while a turn runs, and hands
/// the answers back: the test proves what the loop announced and what the mode applied.
struct DeferringLoop {
    applied: std::sync::mpsc::Sender<Applied>,
}

impl<W: Write> LoopRun<W> for DeferringLoop {
    fn run<T>(
        &self,
        _writer: W,
        start_turn: T,
        _gates: (
            std::sync::mpsc::Receiver<PermissionRecord>,
            std::sync::mpsc::Sender<PermissionRecord>,
        ),
        hand: ModeHand,
        _catalogs: PickerCatalogs,
    ) -> core::result::Result<(), String>
    where
        T: StartTurn + Send + Sync + 'static,
    {
        start_turn.start_turn(turn_request("the running prompt"));
        // The first frame the turn's fold answers is the proof that the turn is
        // running: every selection below arrives while the mode is inside its turn arm.
        loop {
            let posting = hand
                .postings
                .recv()
                .map_err(|_| "the mode posted nothing".to_string())?;
            if matches!(posting, LoopPosting::Frame(_)) {
                break;
            }
        }
        for ask in [
            SelectionAsk::Command {
                text: "/new".to_string(),
            },
            SelectionAsk::Switch(UiRequest::SwitchModel {
                spec: "anthropic/claude-sonnet-4".to_string(),
            }),
            SelectionAsk::Switch(UiRequest::SwitchAgent {
                name: "reviewer".to_string(),
            }),
        ] {
            hand.selections.apply(ask);
        }
        next_report(&hand.postings)?;

        // The turn is over: the mode serves the queue it holds, in the order the
        // selections arrived. The turn's own frames may still land, and the boot's
        // identity pair came first, so both are folded past here.
        let mut postings = Vec::new();
        while postings.len() < 2 {
            let posting = hand
                .postings
                .recv()
                .map_err(|_| "the command answered nothing".to_string())?;
            if matches!(posting, LoopPosting::Frame(_) | LoopPosting::Status(_)) {
                continue;
            }
            postings.push(posting);
        }
        let mut switches = Vec::new();
        for _ in 0..2 {
            switches.push(
                hand.switches
                    .recv()
                    .map_err(|_| "the switch answered nothing".to_string())?,
            );
        }
        self.applied
            .send(Applied { switches, postings })
            .map_err(|_| "the test dropped its end".to_string())
    }
}

// endregion:    --- Deferral

// region:    --- Warning

/// A loop script that runs one turn and hands back the warning the turn narrated
/// beside the rows its settle carries: the two facts the surface's contract keeps
/// apart.
struct NarratedWarningLoop {
    warning: std::sync::mpsc::Sender<String>,
    outcome: std::sync::mpsc::Sender<TurnReport>,
}

impl<W: Write> LoopRun<W> for NarratedWarningLoop {
    fn run<T>(
        &self,
        _writer: W,
        start_turn: T,
        _gates: (
            std::sync::mpsc::Receiver<PermissionRecord>,
            std::sync::mpsc::Sender<PermissionRecord>,
        ),
        hand: ModeHand,
        _catalogs: PickerCatalogs,
    ) -> core::result::Result<(), String>
    where
        T: StartTurn + Send + Sync + 'static,
    {
        start_turn.start_turn(turn_request("the running prompt"));
        loop {
            let posting = hand
                .postings
                .recv()
                .map_err(|_| "the mode posted nothing".to_string())?;
            match posting {
                LoopPosting::Warning(text) => {
                    self.warning
                        .send(text)
                        .map_err(|_| "the test dropped its end".to_string())?;
                    break;
                }
                LoopPosting::Frame(_) | LoopPosting::Status(_) => continue,
                other => return Err(format!("a turn narrated no warning: {other:?}")),
            }
        }
        let report = next_report(&hand.postings)?;
        self.outcome
            .send(report)
            .map_err(|_| "the test dropped its end".to_string())
    }
}

// endregion:    --- Warning

// region:    --- Tests

/// WHEN one turn runs as `--mode tty`, THEN the surface paints the transcript —
/// prompt, streamed answer, tool card — and none of the headless log's rows.
#[tokio::test]
async fn test_mode_tty_run_paints_the_transcript_and_no_log_rows() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(turn_records());
    let capture = SharedBuffer::default();

    // -- Exec
    let value = run_tty_mode(
        &mut runtime,
        Some("hello there".to_string()),
        None,
        options(),
        A2aContext::default(),
        capture.clone(),
    )
    .await
    .map_err(|e| format!("the tty turn must complete: {e}"))?;
    let frame = capture.text();

    // -- Check: the transcript is there.
    assert_eq!(
        value,
        Value::string("hello there", Span::unknown()),
        "the turn's response value is the mode's result"
    );
    for expected in ["╎ hello there", "  the answer", "  ⚙ ✓ read → src/plan.rs"] {
        assert!(
            frame.contains(expected),
            "the frame must carry {expected:?}:\n{frame}"
        );
    }

    // -- Check: none of the headless log's rows are there.
    for forbidden in ["turn started", "task completed", "✓ completed (tools="] {
        assert!(
            !frame.contains(forbidden),
            "a tty run must paint no {forbidden:?}:\n{frame}"
        );
    }
    assert!(
        !frame.lines().any(|line| line.trim_start().starts_with('{')),
        "a tty run must emit no JSON line:\n{frame}"
    );
    assert!(
        !frame.contains('\x1b'),
        "a run without a terminal writes no escape:\n{frame:?}"
    );
    Ok(())
}

/// WHEN a run carries a prompt, THEN the single turn is the surface: the loop
/// hosts only the session the caller handed nothing in for, on a terminal.
#[test]
fn test_mode_tty_opens_loop_only_for_a_promptless_terminal() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        (None, true, true),
        (None, false, false),
        (Some("hello"), true, false),
        (Some("hello"), false, false),
    ];

    // -- Exec & Check
    for (prompt, stdin_is_terminal, expected) in cases {
        assert_eq!(
            opens_loop(prompt, stdin_is_terminal),
            expected,
            "prompt {prompt:?} with a terminal stdin of {stdin_is_terminal}"
        );
    }
    Ok(())
}

/// WHEN a session with no prompt hosts the loop, THEN each prompt the loop asks
/// for runs one turn on the same runtime, and its settle carries that turn's
/// frame rows.
#[tokio::test]
async fn test_mode_tty_loop_host_runs_one_turn_per_prompt() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(turn_records());
    let (outcomes_tx, outcomes_rx) = std::sync::mpsc::channel();
    let script = ScriptedLoop {
        prompts: vec!["first prompt".to_string(), "second prompt".to_string()],
        outcomes: outcomes_tx,
    };

    // -- Exec
    let value = run_tty_loop_mode(
        &mut runtime,
        options(),
        A2aContext::default(),
        std::io::sink(),
        script,
    )
    .await
    .map_err(|e| format!("the loop session must complete: {e}"))?;

    // -- Check: every prompt ran one turn, and each frame names its own prompt.
    assert_eq!(
        value,
        Value::nothing(Span::unknown()),
        "a clean quit is the session's result"
    );
    let reports: Vec<TurnReport> = outcomes_rx.try_iter().collect();
    assert_eq!(reports.len(), 2, "one settle per prompt the loop asked for");
    let frames = reports
        .into_iter()
        .map(|report| {
            report
                .rows
                .map_err(|reason| format!("a turn settled no rows: {reason}"))
        })
        .collect::<core::result::Result<Vec<_>, _>>()?;
    for (frame, prompt) in frames.iter().zip(["first prompt", "second prompt"]) {
        assert!(
            frame.iter().any(|row| row.contains(&format!("╎ {prompt}"))),
            "the frame must carry {prompt:?}: {frame:?}"
        );
        assert!(
            frame.iter().any(|row| row.contains("the answer")),
            "the frame must carry the turn's answer: {frame:?}"
        );
    }
    Ok(())
}

/// WHEN `/new`, a model switch, and an agent switch are confirmed while a turn runs,
/// THEN every one of them applies only after that turn finishes, in the order they
/// arrived: nothing is dropped, and the session moves once the turn that owned it is
/// over.
#[tokio::test]
async fn test_mode_tty_loop_applies_a_deferral_when_the_turn_finishes() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(turn_records());
    let (applied_tx, applied_rx) = std::sync::mpsc::channel();
    let script = DeferringLoop {
        applied: applied_tx,
    };

    // -- Exec
    run_tty_loop_mode(
        &mut runtime,
        options(),
        A2aContext::default(),
        std::io::sink(),
        script,
    )
    .await
    .map_err(|e| format!("the loop session must complete: {e}"))?;

    // -- Check: the mint ran, and it ran after the turn it was queued behind.
    assert_eq!(
        runtime.rewrites,
        vec![Rewrite::NewSession],
        "the deferred /new reached the router once the turn was over"
    );
    let applied = applied_rx
        .try_recv()
        .map_err(|err| format!("the loop applied nothing: {err}"))?;
    assert_eq!(
        applied.postings,
        vec![
            LoopPosting::SessionStarted,
            LoopPosting::Command {
                rows: Vec::new(),
                usage: Vec::new(),
            },
        ],
        "the mint answers the surface before it hands over its rows"
    );
    assert!(
        matches!(applied.switches.first(), Some(SwitchReport::Model(Err(_)))),
        "the model switch applied, in the order it was confirmed: {:?}",
        applied.switches
    );
    assert!(
        matches!(applied.switches.get(1), Some(SwitchReport::Agent(Err(_)))),
        "and the agent switch was not dropped by it: {:?}",
        applied.switches
    );
    Ok(())
}

/// WHEN a turn narrates a warning, THEN the surface is handed it as footer state and
/// the turn's own settle carries no row of it: a resumed session replays none.
#[tokio::test]
async fn test_mode_tty_loop_routes_a_turns_warning_to_the_footer() -> Result<()> {
    // -- Setup & Fixtures
    let text = "the context is nearly full";
    let mut runtime = TranscriptRuntime::new(turn_records()).with_turn_warning(text);
    let (warning_tx, warning_rx) = std::sync::mpsc::channel();
    let (outcome_tx, outcome_rx) = std::sync::mpsc::channel();
    let script = NarratedWarningLoop {
        warning: warning_tx,
        outcome: outcome_tx,
    };

    // -- Exec
    run_tty_loop_mode(
        &mut runtime,
        options(),
        A2aContext::default(),
        std::io::sink(),
        script,
    )
    .await
    .map_err(|e| format!("the loop session must complete: {e}"))?;

    // -- Check
    assert_eq!(
        warning_rx.try_recv().ok(),
        Some(text.to_string()),
        "the narration's warning reaches the status line, in its own words"
    );
    let report = outcome_rx
        .try_recv()
        .map_err(|err| format!("the turn settled nothing: {err}"))?;
    let rows = report
        .rows
        .map_err(|reason| format!("a turn settled no rows: {reason}"))?;
    assert!(
        !rows.iter().any(|row| row.contains(text)),
        "no row of the warning is left for a replay: {rows:?}"
    );
    Ok(())
}

// endregion:    --- Tests

// region:    --- Test Support

/// The turn request a scripted loop submits: the prompt, and no identity fact.
fn turn_request(prompt: &str) -> TurnRequest {
    TurnRequest {
        prompt: prompt.to_string(),
        ..TurnRequest::default()
    }
}

/// The loop's own reading of the next settled turn.
///
/// The postings channel is the one path a turn's report travels, so a script that
/// wants it reads past the frames and the boot's status until it arrives.
fn next_report(
    postings: &std::sync::mpsc::Receiver<LoopPosting>,
) -> core::result::Result<TurnReport, String> {
    loop {
        match postings
            .recv()
            .map_err(|_| "the mode posted nothing".to_string())?
        {
            LoopPosting::Turn(report) => return Ok(report),
            _ => continue,
        }
    }
}

// endregion:    --- Test Support
