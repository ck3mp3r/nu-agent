//! The boundary pair: the echo's gap under a settled reply.

// region:    --- Modules

use crate::tty_loop::LoopPaint;
use crate::tty_loop::msg::{LoopKey, LoopMsg};

use super::super::support::{quit, regions, settle_reply};
use super::Result;
use super::fixtures::{host_with_drawer, quit_on_ctrl_c};

// endregion: --- Modules

// region:    --- Boundary pair

/// WHEN a prompt is echoed under a settled reply, THEN the echo SHALL open on the
/// pair gap the plan gives the two — one bare row and one bleeding the user
/// block's rail — and the block SHALL land exactly once.
///
/// The reply is settled into the session's drawer first, which is what a turn does
/// with the frame it painted: the drawer owns the item list, so the echo is the
/// plan's slice under that frame and not a gap composed beside it.
#[test]
fn test_host_echo_keeps_the_pair_gap_under_a_settled_reply() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx, drawer) = host_with_drawer(LoopPaint::default());
    settle_reply(&drawer, "the reply")?;
    for ch in "hi".chars() {
        tx.send(LoopMsg::Key(LoopKey::Char(ch)))?;
    }
    tx.send(LoopMsg::Key(LoopKey::Enter))?;
    quit(&tx)?;

    // -- Exec
    host.run(quit_on_ctrl_c)?;

    // -- Check: the pair, then the block the echo draws.
    let painted = writer.painted();
    let echo = regions(&painted)
        .into_iter()
        .filter(|region| region.left_behind)
        .find(|region| region.rows.iter().any(|row| row == " ╎ hi"))
        .ok_or("the prompt echoes as its own region")?;
    assert_eq!(
        echo.rows.len(),
        4,
        "the pair and the block's two rows: {:?}",
        echo.rows
    );
    assert_eq!(
        echo.rows.first(),
        Some(&" ".to_string()),
        "the pair opens bare, on the pane: {:?}",
        echo.rows
    );
    assert_eq!(
        echo.rows.get(1).map(|row| row.trim_end()),
        Some(" ╎"),
        "and closes on the box's rail: {:?}",
        echo.rows
    );
    assert_eq!(
        echo.rows.get(2),
        Some(&" ╎ hi".to_string()),
        "the block opens on its prose: {:?}",
        echo.rows
    );
    assert_eq!(
        regions(&painted)
            .into_iter()
            .filter(|region| region.left_behind)
            .flat_map(|region| region.rows.clone())
            .filter(|row| row == " ╎ hi")
            .count(),
        1,
        "the prompt lands exactly once: {painted:?}"
    );
    Ok(())
}

// endregion: --- Boundary pair
