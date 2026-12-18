//! The live block's beat: the spinner that steps while a turn owns the line.

// region:    --- Modules

use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::status::LoopStatus;

use super::super::support::{RecordingWriter, quit, regions};
use super::Result;
use super::fixtures::{host, quit_on_ctrl_c};

// endregion: --- Modules

// region:    --- Animation

/// WHEN the animation's beat arrives while a turn owns the line, THEN the loop paints the
/// live block again and the footer's indicator is a busy frame: the spinner steps between
/// a turn's records, on the host's beat, and nothing but a repaint moves for it.
#[test]
fn test_host_repaints_the_live_block_on_the_animation_beat() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Status(LoopStatus::new("anthropic/x", None)))?;
    for ch in "go".chars() {
        tx.send(LoopMsg::Key(LoopKey::Char(ch)))?;
    }
    tx.send(LoopMsg::Key(LoopKey::Enter))?;
    tx.send(LoopMsg::Tick)?;
    quit(&tx)?;

    // -- Exec
    host.run(quit_on_ctrl_c)?;

    // -- Check
    let busy = regions(&writer.painted())
        .into_iter()
        .filter(|region| {
            region.rows.last().is_some_and(|row| {
                ["◐", "◓", "◑", "◒"]
                    .iter()
                    .any(|glyph| row.trim_start().starts_with(glyph))
            })
        })
        .count();
    assert!(
        busy >= 2,
        "the turn's start and the beat each paint the running footer: {busy} regions"
    );
    Ok(())
}

/// WHEN a turn owns the line and no message follows it, THEN the loop beats the animation
/// itself: the spinner keeps stepping while the session is silent, which is the whole of a
/// running turn's quiet.
#[test]
fn test_host_beats_the_animation_while_a_turn_runs() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Status(LoopStatus::new("anthropic/x", None)))?;
    tx.send(LoopMsg::Key(LoopKey::Char('x')))?;
    tx.send(LoopMsg::Key(LoopKey::Enter))?;
    let painted = writer.clone();

    // -- Exec
    let running = std::thread::spawn(move || host.run(quit_on_ctrl_c));
    // The turn's start paint is the last message the loop will ever see: wait for it, then
    // watch what a silent running turn paints on its own.
    wait_until(|| busy_painted(&painted))?;
    let before = painted.painted().len();
    std::thread::sleep(SILENT_WAIT);
    let after = painted.painted().len();
    quit(&tx)?;
    running.join().map_err(|_| "the host thread panicked")??;

    // -- Check
    assert!(
        after > before,
        "a silent running turn repaints itself: {before} -> {after} bytes"
    );
    Ok(())
}

/// How long a silent running turn is watched for: the spinner's cadence twice over, with
/// the slack a loaded machine needs.
const SILENT_WAIT: std::time::Duration = std::time::Duration::from_millis(400);

/// Whether the surface has painted a running footer: the turn's start has reached it.
fn busy_painted(painted: &RecordingWriter) -> bool {
    regions(&painted.painted()).into_iter().any(|region| {
        region.rows.last().is_some_and(|row| {
            ["◐", "◓", "◑", "◒"]
                .iter()
                .any(|glyph| row.trim_start().starts_with(glyph))
        })
    })
}

/// Wait for `ready` to hold, in short steps, and report the wait if it never does.
fn wait_until(ready: impl Fn() -> bool) -> Result<()> {
    for _ in 0..400 {
        if ready() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    Err("the surface never reached the state the test waits for".into())
}

// endregion: --- Animation
