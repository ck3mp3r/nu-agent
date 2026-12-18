//! The streamed turn: the fold's finished rows, its live tail, and the prompts the
//! loop echoes around them.

// region:    --- Modules

use crate::transcript_view::StreamedRows;
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::status::LoopStatus;

use super::super::support::{quit, regions, tail_message, transcript};
use super::Result;
use super::fixtures::{host, quit_on_ctrl_c};

// endregion: --- Modules

// region:    --- Streamed turn

/// WHEN the running turn's fold answers rows, THEN the finished ones print above
/// the live region once and the open tail rides inside it, where the next arrival
/// replaces it.
#[test]
fn test_host_paints_a_frames_finished_rows_and_keeps_its_tail_live() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Frame(StreamedRows {
        finished: vec!["row one".to_string()],
        open: vec![tail_message(1, "still streaming")],
    }))?;
    quit(&tx)?;

    // -- Exec
    host.run(quit_on_ctrl_c)?;

    // -- Check
    let painted = regions(&writer.painted());
    assert!(
        painted
            .iter()
            .any(|region| region.left_behind && region.rows == vec![" row one".to_string()]),
        "the finished row is left behind: {painted:?}"
    );
    let live = painted.last().ok_or("a live region")?;
    assert!(
        !live.left_behind,
        "the last paint leaves its block live: {live:?}"
    );
    assert_eq!(
        live.rows.first().map(String::as_str),
        Some("   still streaming"),
        "the open tail is the live block's first row: {:?}",
        live.rows
    );
    Ok(())
}

/// WHEN the turn settles, THEN the tail the loop was growing leaves the live
/// block: the settle's rows are the transcript's.
#[test]
fn test_host_commits_the_tail_when_the_turn_settles() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Frame(StreamedRows {
        finished: Vec::new(),
        open: vec![tail_message(1, "still streaming")],
    }))?;
    tx.send(transcript(&["still streaming", "settled"]))?;
    quit(&tx)?;

    // -- Exec
    host.run(quit_on_ctrl_c)?;

    // -- Check
    let painted = regions(&writer.painted());
    assert!(
        painted.iter().any(|region| region.left_behind
            && region.rows == vec![" still streaming".to_string(), " settled".to_string()]),
        "the settle leaves the whole frame behind: {painted:?}"
    );
    let live = painted.last().ok_or("a live region")?;
    assert!(
        !live.rows.iter().any(|row| row.contains("still streaming")),
        "the tail is not painted twice: {:?}",
        live.rows
    );
    Ok(())
}

/// WHEN the user submits a prompt, THEN its user row paints as the turn starts —
/// once, as the drawer plans it — and never again at the settle.
#[test]
fn test_host_echoes_a_submitted_prompt_before_the_turn() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    for ch in "hi".chars() {
        tx.send(LoopMsg::Key(LoopKey::Char(ch)))?;
    }
    tx.send(LoopMsg::Key(LoopKey::Enter))?;
    quit(&tx)?;

    // -- Exec
    host.run(quit_on_ctrl_c)?;

    // -- Check
    let painted = regions(&writer.painted());
    assert_eq!(
        painted
            .iter()
            .filter(|region| region.left_behind)
            .flat_map(|region| region.rows.clone())
            .filter(|row| row == " ╎ hi")
            .count(),
        1,
        "the prompt echoes exactly once: {painted:?}"
    );
    Ok(())
}

/// WHEN the loop holds a session's identity, THEN the prompt it echoes SHALL
/// close with that identity pair — the facts the loop holds — and with no stamp
/// of its own: the instant is the record's, published by the boundary that
/// accepted the prompt.
#[test]
fn test_host_echo_carries_the_loop_identity_pair() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Status(LoopStatus::new(
        "anthropic/x",
        Some("reviewer".to_string()),
    )))?;
    for ch in "hi".chars() {
        tx.send(LoopMsg::Key(LoopKey::Char(ch)))?;
    }
    tx.send(LoopMsg::Key(LoopKey::Enter))?;
    quit(&tx)?;

    // -- Exec
    host.run(quit_on_ctrl_c)?;

    // -- Check: the echoed block is its own box — the top margin, the prose row, the
    // margin row and the identity pair, and its own bottom bled row.
    let echo = regions(&writer.painted())
        .into_iter()
        .filter(|region| region.left_behind)
        .find(|region| region.rows.iter().any(|row| row == " ╎ hi"))
        .ok_or("the prompt echoes as its own region")?;
    assert_eq!(
        echo.rows.len(),
        5,
        "the block's margins, the prose, the margin row and the footer row: {:?}",
        echo.rows
    );
    assert_eq!(
        echo.rows.get(1),
        Some(&" ╎ hi".to_string()),
        "the prose row sits under the block's own margin: {:?}",
        echo.rows
    );
    let footer = echo.rows.get(3).ok_or("the echo's footer row")?;
    assert!(
        footer.ends_with("reviewer · anthropic/x"),
        "the echo closes with the identity pair: {footer:?}"
    );
    assert_eq!(
        footer.matches(" · ").count(),
        1,
        "the echo stamps nothing of its own: {footer:?}"
    );
    Ok(())
}

/// WHEN a prompt is queued behind the running turn, THEN the merged stack draws
/// above the framed composer — the separator row, the padding line, the prompt
/// rows, the closing padding line — and the frame carries no count (`:979`).
#[test]
fn test_host_stacks_the_merged_queue_block_above_the_composer_frame() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    for ch in "first".chars() {
        tx.send(LoopMsg::Key(LoopKey::Char(ch)))?;
    }
    tx.send(LoopMsg::Key(LoopKey::Enter))?;
    for ch in "second".chars() {
        tx.send(LoopMsg::Key(LoopKey::Char(ch)))?;
    }
    tx.send(LoopMsg::Key(LoopKey::Enter))?;
    quit(&tx)?;

    // -- Exec
    host.run(quit_on_ctrl_c)?;

    // -- Check
    let painted = regions(&writer.painted());
    let live = painted.last().ok_or("a live region")?;
    assert_eq!(
        live.rows.first().map(String::as_str),
        Some(" "),
        "the block opens on the row that separates it from the transcript: {:?}",
        live.rows
    );
    let prompt = live
        .rows
        .iter()
        .position(|row| row == " ╎ second")
        .ok_or("the queued prompt's row")?;
    assert_eq!(
        prompt, 3,
        "the block's own margin and one padding line above the text: {:?}",
        live.rows
    );
    assert!(
        live.rows
            .get(prompt + 3)
            .is_some_and(|row| row.starts_with(" ╭")),
        "the block's margin, one padding line below the text, then the composer frame: {:?}",
        live.rows
    );
    assert!(
        !live.rows.iter().any(|row| row.contains("queued]")),
        "the frame carries no queue tail: {:?}",
        live.rows
    );
    Ok(())
}

// endregion: --- Streamed turn
