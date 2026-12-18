//! The host's selector and switch: the confirmed command the cycle hands the mode,
//! the session a typed argument names, the applied theme, and the banner a new
//! session reopens on.

use agnt_render::transcript::entry::STARTUP_LOGOS;
use agnt_runtime::orchestrator::events::UiRequest;

use crate::tty_loop::LoopPaint;
use crate::tty_loop::effect::{Effect, LoopFlow, SelectionAsk};
use crate::tty_loop::executor::{ChannelLog, EffectExecutor};
use crate::tty_loop::host::{FALLBACK_COLUMNS, FALLBACK_ROWS, LoopHost};
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::report::{AttachedSession, SwitchReport};
use crate::tty_loop::status::LoopStatus;

use super::host::{host, quit_on_ctrl_c};
use super::support::{
    Opened, RecordingWriter, echo_of_submission, plain, quit, regions, transcript,
};
use super::support_executors::{
    RecordingCancels, RecordingGates, RecordingRawMode, RecordingSelections, RecordingTurns,
};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// A host over `writer` painting on the production fallback surface.
///
/// The two tests that build their own host assert what the cycle hands the mode, not what it
/// paints; naming the size anyway keeps the probe out of their paint, so a run in a 32-column
/// pane drives exactly the loop a run with no pane at all does.
fn fallback_host(
    writer: RecordingWriter,
    rx: std::sync::mpsc::Receiver<LoopMsg>,
) -> LoopHost<RecordingWriter> {
    LoopHost::from_size(
        writer,
        rx,
        super::support::surface_at(LoopPaint::default(), crate::transcript_view::DEFAULT_WIDTH),
        FALLBACK_COLUMNS,
        FALLBACK_ROWS,
    )
}

// endregion:    --- Fixtures

// region:    --- Switch

/// WHEN the palette confirms a command, THEN the cycle hands it to the mode: the
/// command line the user saw is the submission, so the mode parses the one
/// grammar and serves the class it reads.
#[test]
fn test_host_cycle_hands_the_confirmed_command_to_the_mode() -> Result<()> {
    // -- Setup & Fixtures
    let writer = RecordingWriter::default();
    let (tx, rx) = std::sync::mpsc::channel();
    let selections = RecordingSelections::default();
    let mut executor = EffectExecutor::new(
        ChannelLog::new(tx.clone()),
        RecordingTurns::default(),
        RecordingGates::default(),
        RecordingRawMode::healthy(),
        selections.clone(),
        RecordingCancels::default(),
    );
    let mut host = fallback_host(writer, rx);
    for ch in ["/", "h", "e", "l", "p"]
        .iter()
        .flat_map(|text| text.chars())
    {
        tx.send(LoopMsg::Key(LoopKey::Char(ch)))?;
    }
    tx.send(LoopMsg::Key(LoopKey::Enter))?;
    let quit = tx.clone();

    // -- Exec
    host.run(|effect| {
        // The answer to a confirmed row is queued behind the effect that asked
        // for it, so the quit follows that effect instead of racing the row.
        let quitting = matches!(effect, Effect::Select(_));
        let flow = executor.execute(effect);
        if quitting {
            let _ = quit.send(LoopMsg::Key(LoopKey::CtrlC));
            let _ = quit.send(LoopMsg::Key(LoopKey::CtrlC));
        }
        flow
    })?;

    // -- Check
    let applied = selections.applied();
    assert_eq!(applied.len(), 1, "one submission, one command");
    assert!(
        matches!(&applied[0], SelectionAsk::Command { text } if text == "/help"),
        "the confirmed row leaves as the command line the user saw"
    );
    Ok(())
}

/// WHEN the user types `/session <id>` and submits, THEN the cycle hands the mode
/// the switch the argument names: the argument reaches the session switch instead
/// of being dropped at a picker or cleared with the line.
#[test]
fn test_host_cycle_switches_to_the_typed_session() -> Result<()> {
    // -- Setup & Fixtures
    let writer = RecordingWriter::default();
    let (tx, rx) = std::sync::mpsc::channel();
    let selections = RecordingSelections::default();
    let mut executor = EffectExecutor::new(
        ChannelLog::new(tx.clone()),
        RecordingTurns::default(),
        RecordingGates::default(),
        RecordingRawMode::healthy(),
        selections.clone(),
        RecordingCancels::default(),
    );
    let mut host = fallback_host(writer, rx);
    for ch in "/session sess-7".chars() {
        tx.send(LoopMsg::Key(LoopKey::Char(ch)))?;
    }
    tx.send(LoopMsg::Key(LoopKey::Enter))?;
    let quit = tx.clone();

    // -- Exec
    host.run(|effect| {
        let quitting = matches!(effect, Effect::Select(_));
        let flow = executor.execute(effect);
        if quitting {
            let _ = quit.send(LoopMsg::Key(LoopKey::CtrlC));
            let _ = quit.send(LoopMsg::Key(LoopKey::CtrlC));
        }
        flow
    })?;

    // -- Check
    let applied = selections.applied();
    assert_eq!(applied.len(), 1, "one submission, one switch");
    assert!(
        matches!(
            &applied[0],
            SelectionAsk::Switch(UiRequest::SwitchSession { id }) if id == "sess-7"
        ),
        "the typed argument is the session the mode attaches"
    );
    Ok(())
}

/// WHEN the mode answers a confirmed row, THEN the host paints the switch's outcome
/// above the prompt line, and a session switch paints the transcript it attached —
/// an applied model switch paints no row of its own.
#[test]
fn test_host_paints_the_switch_the_mode_applied() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::SwitchApplied(SwitchReport::Model(Ok(
        LoopStatus::new("anthropic/x", None),
    ))))?;
    tx.send(LoopMsg::SwitchApplied(SwitchReport::Session(Ok(
        AttachedSession::new(
            vec!["╎ the plan".to_string()],
            LoopStatus::new("anthropic/x", None),
        ),
    ))))?;
    quit(&tx)?;

    // -- Exec
    host.run(|effect| {
        if effect == Effect::Quit {
            LoopFlow::Stop
        } else {
            LoopFlow::Continue
        }
    })?;

    // -- Check
    let painted = writer.painted();
    assert!(
        !painted.contains("[model] active:"),
        "the applied model switch paints no row: the status line carries it: {painted:?}"
    );
    assert!(
        painted.contains("\r ╎ the plan\r\n"),
        "the attached session's transcript is painted: {painted:?}"
    );
    assert!(
        painted.contains("❯ ▏"),
        "the prompt line stays live: {painted:?}"
    );
    Ok(())
}

/// WHEN the mode answers with the theme it applied, THEN the rows this surface
/// derives itself paint in that theme from then on, and no row names it: the
/// colors are the confirmation.
#[test]
fn test_host_repaints_its_own_rows_in_the_applied_theme() -> Result<()> {
    // -- Setup & Fixtures
    let untouched = echo_of_submission(None)?;
    let applied = echo_of_submission(Some(agnt_render::ThemeName::Dracula))?;

    // -- Check
    let painted = plain(&applied.1);
    assert!(
        !painted.contains("[theme]"),
        "the applied theme paints no row: {painted:?}"
    );
    assert_ne!(
        applied.0, untouched.0,
        "the prompt echo paints in the theme the mode applied: {:?}",
        applied.0
    );
    assert!(
        painted.contains("❯ ▏"),
        "the prompt line stays live: {:?}",
        applied.1
    );
    Ok(())
}

/// WHEN `/new` mints a session, THEN the pane the departed one filled is cleared from
/// its own first row and the startup banner is painted there again: the new session
/// opens on the logo the first one did.
#[test]
fn test_host_clears_the_pane_and_repaints_the_banner_on_a_session_start() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    let logo = STARTUP_LOGOS.first().ok_or("the pool holds a logo")?;
    let opening = logo
        .lines()
        .next()
        .ok_or("the logo has a row")?
        .trim()
        .to_string();
    tx.send(LoopMsg::Resize {
        columns: 60,
        rows: 40,
    })?;
    tx.send(transcript(&["a row of the session that left"]))?;
    tx.send(LoopMsg::Command {
        rows: vec!["a command's row".to_string()],
        usage: Vec::new(),
    })?;
    tx.send(LoopMsg::SessionStarted)?;
    quit(&tx)?;

    // -- Exec
    host.run(quit_on_ctrl_c)?;

    // -- Check: the last paint that carries the banner opens on the pane's own top row,
    // after the rows of the session that left were painted.
    let stream = regions(&writer.painted());
    let opens: Vec<usize> = stream
        .iter()
        .enumerate()
        .filter(|(_, region)| region.rows.iter().any(|row| row.trim() == opening))
        .map(|(index, _)| index)
        .collect();
    let reopened = opens.last().copied().ok_or("the banner is painted")?;
    assert_eq!(
        stream[reopened].opened,
        Opened::Erase(1),
        "the clear starts at the pane's first row, not at the live region's: {stream:?}"
    );

    // -- Check: nothing of the session that left stands in the pane the banner reopened.
    let departed = stream[reopened..]
        .iter()
        .flat_map(|region| region.rows.iter())
        .any(|row| row.contains("the session that left") || row.contains("a command's row"));
    assert!(!departed, "the departed rows are cleared: {stream:?}");
    Ok(())
}

// endregion: --- Switch
