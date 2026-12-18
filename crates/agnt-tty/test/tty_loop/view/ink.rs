//! The ink goldens: what each block's spans wear, and the contract that the ink
//! never changes the text.
//!
//! The colours are the TUI's mapping, by name: the footer's indicator in the
//! running and done inks, the agent in the assistant's, the separators in the
//! separator's, the model in the muted ink, the branch in the focus ink; the
//! palette's chosen row in the focus ink; the gate's keys in the running ink; the
//! banner in the banner ink; the composer's frame and its prompt column in the
//! accent inks the pane paints the input box in.
//!
//! The frames carry their own region: the composer's box and the gate card are the two
//! surfaces this mode draws a box around, and each wears the ink the pane's own input
//! box wears in the same state. What a box would wear is pinned there, not here: the
//! pickers and panels are frameless by ruling.

use crate::tty_loop::selector::{SelectorKind, SelectorModel, SelectorOption};
use crate::tty_loop::status::{LoopStatus, StatusNote};
use crate::tty_loop::view::{
    view_boot_banner, view_composer_frame, view_gate, view_message, view_quit_hint, view_selector,
    view_stats_band, view_status,
};

use super::super::support::plain;
use super::support::{
    NOW, WIDE, colored, composer, idle, ink_of, inks, model_option, paint, running, stats_band,
    theme,
};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Footer

/// WHEN the footer paints with colours on, THEN every segment wears the role the
/// TUI's footer names for it: the done indicator, the agent, the separator, the
/// model.
#[test]
fn test_ink_status_paints_the_footer_roles() -> Result<()> {
    // -- Setup & Fixtures
    let status = LoopStatus::new("anthropic/x", Some("reviewer".to_string()));
    let theme = theme();

    // -- Exec
    let rows = view_status(&status, None, WIDE, &colored());
    let row = rows.join("\n");

    // -- Check
    assert_eq!(
        inks(&row),
        vec![
            ink_of(theme.success),
            ink_of(theme.assistant),
            ink_of(theme.separator),
            ink_of(theme.muted),
            ink_of(theme.separator),
            ink_of(theme.muted),
        ],
        "the indicator, the agent, the separator, the model, and the zeroed tail: {row:?}"
    );
    Ok(())
}

/// WHEN a turn runs, THEN the indicator wears the running ink, and a branch the
/// session works on wears the focus ink.
#[test]
fn test_ink_status_paints_the_running_mark_and_the_branch() -> Result<()> {
    // -- Setup & Fixtures
    let status = LoopStatus::new("anthropic/x", None).with_location(None, Some("main".to_string()));
    let theme = theme();

    // -- Exec
    let rows = view_status(&status, Some(0), WIDE, &colored());
    let busy = rows.join("\n");

    // -- Check
    assert_eq!(
        inks(&busy).first().map(String::as_str),
        Some(ink_of(theme.running).as_str()),
        "the busy mark wears the running ink: {busy:?}"
    );
    assert!(
        inks(&busy).contains(&ink_of(theme.focus)),
        "the branch wears the focus ink: {busy:?}"
    );
    Ok(())
}

// endregion: --- Footer

// region:    --- Stats band

/// WHEN the render-stats band paints with colours on, THEN both rows wear the meta
/// ink the TUI's band wears: the band is chrome, not a fact a lane owns.
#[test]
fn test_ink_stats_band_paints_both_rows_in_the_meta_ink() -> Result<()> {
    // -- Setup & Fixtures
    let theme = theme();

    // -- Exec
    let rows = view_stats_band(&stats_band(), WIDE, &colored());

    // -- Check
    assert_eq!(
        rows.len(),
        2,
        "the band paints both rows at the golden width"
    );
    for row in &rows {
        assert_eq!(
            inks(row),
            vec![ink_of(theme.muted)],
            "the band is the meta ink: {row:?}"
        );
    }
    Ok(())
}

// endregion: --- Stats band

// region:    --- Quit hint

/// WHEN the quit confirmation's hint paints with colours on, THEN it wears the
/// muted ink the TUI's status message wears.
#[test]
fn test_ink_quit_hint_paints_the_muted_ink() -> Result<()> {
    // -- Setup & Fixtures
    let theme = theme();

    // -- Exec
    let row = view_quit_hint(true, WIDE, &colored()).ok_or("a row")?;

    // -- Check
    assert_eq!(
        inks(&row),
        vec![ink_of(theme.muted)],
        "the hint is the footer's muted ink: {row:?}"
    );
    Ok(())
}

// endregion: --- Quit hint

// region:    --- Transient line

/// WHEN the stop marker paints with colours on, THEN it wears the notice lane's ink:
/// it reports a fact about the turn, not a key waiting for an answer.
#[test]
fn test_ink_message_paints_the_stop_marker_in_the_notice_ink() -> Result<()> {
    // -- Setup & Fixtures
    let theme = theme();

    // -- Exec
    let row = view_message(&StatusNote::TurnStopped, WIDE, &colored());

    // -- Check
    assert_eq!(
        inks(&row),
        vec![ink_of(theme.notice)],
        "the marker is the notice ink: {row:?}"
    );
    Ok(())
}

/// WHEN a warning paints with colours on, THEN it wears the failure ink — the slot the
/// TUI paints the same narration in — so the row that says something went wrong reads
/// as one.
#[test]
fn test_ink_message_paints_a_warning_in_the_failure_ink() -> Result<()> {
    // -- Setup & Fixtures
    let theme = theme();
    let note = StatusNote::Warning("nothing to compact".to_string());

    // -- Exec
    let row = view_message(&note, WIDE, &colored());

    // -- Check
    assert_eq!(
        inks(&row),
        vec![ink_of(theme.error)],
        "the warning is the failure ink: {row:?}"
    );
    Ok(())
}

/// WHEN the cancel confirmation paints with colours on, THEN it wears the muted ink
/// the quit confirmation's hint wears: both are a press waiting for its second one.
#[test]
fn test_ink_message_paints_the_arm_in_the_muted_ink() -> Result<()> {
    // -- Setup & Fixtures
    let theme = theme();

    // -- Exec
    let row = view_message(&StatusNote::CancelArmed, WIDE, &colored());

    // -- Check
    assert_eq!(
        inks(&row),
        vec![ink_of(theme.muted)],
        "the arm is muted ink: {row:?}"
    );
    Ok(())
}

// endregion: --- Transient line

// region:    --- Selector

/// WHEN the selector paints with colours on, THEN the query line and a section head are
/// muted, the chosen row wears the focus ink, and the rows around it wear the pane's body
/// ink — a plain row is body text, which is what leaves the dim ink free for the rows a
/// session no longer fits.
#[test]
fn test_ink_selector_paints_the_chosen_row_in_the_focus_ink() -> Result<()> {
    // -- Setup & Fixtures
    let selector = SelectorModel::new(
        SelectorKind::Palette,
        vec![
            SelectorOption::row("alpha", "the first"),
            SelectorOption::row("beta", "the second"),
        ],
    );
    let theme = theme();

    // -- Exec
    let block = view_selector(&selector, &idle(), WIDE, &colored(), NOW);

    // -- Check
    let rows: Vec<Vec<String>> = block.lines().map(inks).collect();
    assert_eq!(
        rows,
        vec![
            vec![ink_of(theme.muted)],
            vec![ink_of(theme.focus)],
            vec![ink_of(theme.text)]
        ],
        "the query line, the chosen row and the row after it: {block:?}"
    );
    Ok(())
}

/// WHEN a model row is the session's active model, THEN it keeps the focus ink while
/// selected and never dims; the rows the session no longer fits wear the dim ink, and
/// the section head above them wears the quiet title ink.
#[test]
fn test_ink_selector_dims_the_rows_the_session_no_longer_fits() -> Result<()> {
    // -- Setup & Fixtures
    let selector = SelectorModel::new(
        SelectorKind::Model,
        vec![
            model_option("openai/gpt-5", Some(100_000), true),
            model_option("openai/gpt-4o", Some(100_000), false),
            model_option("openai/o3", Some(1_000_000), false),
        ],
    );
    let status = running("openai/gpt-5", Some(200_000));
    let theme = theme();

    // -- Exec
    let block = view_selector(&selector, &status, WIDE, &colored(), NOW);

    // -- Check
    let rows: Vec<Vec<String>> = block.lines().map(inks).collect();
    assert_eq!(
        rows,
        vec![
            vec![ink_of(theme.muted)],
            vec![ink_of(theme.muted)],
            vec![ink_of(theme.notice)],
            vec![ink_of(theme.focus)],
            vec![ink_of(theme.muted)],
            vec![ink_of(theme.text)],
            vec![ink_of(theme.muted)],
        ],
        "the query line, the column names, the head, the active row, the dimmed row, the row \
         that fits and the selected row's footer: {block:?}"
    );
    Ok(())
}

// endregion: --- Selector

// region:    --- Gate

/// WHEN the gate card paints with colours on, THEN its rules and sides wear the focus
/// ink the composer's frame wears — the card stands in the input box, and in this mode
/// the ask is what the keys answer — while its decision keys wear the running ink and
/// its sentences the body ink.
///
/// The frame and the keys resolve to the same accent slot, so the card's own cells are
/// counted apart: five of them — two sides and three keys — take the accent, and the
/// sentences between them carry the body ink.
#[test]
fn test_ink_gate_paints_its_frame_in_the_focus_ink() -> Result<()> {
    // -- Setup & Fixtures
    let theme = theme();

    // -- Exec
    let block = view_gate(WIDE, &colored());

    // -- Check
    let frame = ink_of(theme.focus);
    assert_eq!(
        inks(block.lines().next().unwrap_or_default()),
        vec![frame.clone()],
        "the top rule is the focus ink: {block:?}"
    );
    assert_eq!(
        inks(block.lines().last().unwrap_or_default()),
        vec![frame.clone()],
        "the bottom rule is the focus ink: {block:?}"
    );
    let keys = inks(block.lines().nth(1).unwrap_or_default());
    assert_eq!(
        keys.iter().filter(|run| **run == frame).count(),
        5,
        "the frame's two sides and the three keys take the accent: {block:?}"
    );
    assert_eq!(
        keys.iter()
            .filter(|run| **run == ink_of(theme.text))
            .count(),
        4,
        "the three sentences and the row's fill carry the body ink: {block:?}"
    );
    Ok(())
}

// endregion: --- Gate

// region:    --- Banner

/// WHEN the banner paints with colours on, THEN every row wears the banner ink.
#[test]
fn test_ink_banner_paints_in_the_banner_ink() -> Result<()> {
    // -- Setup & Fixtures
    let theme = theme();

    // -- Exec
    let block = view_boot_banner("ab\nabcd", 10, &colored());

    // -- Check
    for row in block.lines() {
        assert_eq!(
            inks(row),
            vec![ink_of(theme.banner)],
            "the banner ink is the banner's: {row:?}"
        );
    }
    Ok(())
}

// endregion: --- Banner

// region:    --- Composer

/// WHEN the composer paints with colours on, THEN its frame wears the shared focus
/// slot the pane paints the input box's border in, its prompt column the user
/// accent, and its draft the body ink.
///
/// The frame is not muted: `muted` is the transcript's meta role, and a frame
/// that took it would make the focused input box read as one of the pane's quiet
/// rows. The loop's input is the focus — this surface has no second pane to move
/// it to — so every rule and side of the box wears the focus ink.
#[test]
fn test_ink_composer_paints_the_frame_in_the_focus_ink() -> Result<()> {
    // -- Setup & Fixtures
    let model = composer("hello");
    let theme = theme();

    // -- Exec
    let block = view_composer_frame(model.composer(), WIDE, &colored());

    // -- Check
    let rows: Vec<Vec<String>> = block.lines().map(inks).collect();
    assert_eq!(
        rows.first(),
        Some(&vec![ink_of(theme.focus)]),
        "the top rule is the focus ink: {block:?}"
    );
    assert_eq!(
        rows.get(1),
        Some(&vec![
            ink_of(theme.focus),
            ink_of(theme.user_accent),
            ink_of(theme.text),
            ink_of(theme.focus),
        ]),
        "a frame row is its sides in the focus ink, its prompt column in the accent and its \
         draft in the body ink: {block:?}"
    );
    assert_eq!(
        rows.last(),
        Some(&vec![ink_of(theme.focus)]),
        "the bottom rule is the focus ink: {block:?}"
    );
    Ok(())
}

// endregion: --- Composer

// region:    --- Contract

/// WHEN any block paints with colours on, THEN the text is the text the plain
/// surface paints: the ink decides the escapes, never the words.
#[test]
fn test_ink_never_changes_the_words() -> Result<()> {
    // -- Setup & Fixtures
    let status = LoopStatus::new("anthropic/x", Some("reviewer".to_string()))
        .with_location(Some("~/proj".to_string()), Some("main".to_string()));
    let selector = SelectorModel::new(SelectorKind::Model, vec![SelectorOption::row("a", "b")]);
    let model = composer("hello");

    // -- Exec & Check
    let lines = [
        (
            view_status(&status, None, WIDE, &colored()),
            view_status(&status, None, WIDE, &paint()),
        ),
        (
            vec![view_selector(&selector, &status, WIDE, &colored(), NOW)],
            vec![view_selector(&selector, &status, WIDE, &paint(), NOW)],
        ),
        (
            vec![view_composer_frame(model.composer(), WIDE, &colored())],
            vec![view_composer_frame(model.composer(), WIDE, &paint())],
        ),
        (
            vec![view_gate(WIDE, &colored())],
            vec![view_gate(WIDE, &paint())],
        ),
    ];
    for (styled, uncoloured) in lines {
        assert_eq!(
            styled.iter().map(|block| plain(block)).collect::<Vec<_>>(),
            uncoloured,
            "the styled block is the plain block with ink on"
        );
    }
    Ok(())
}

/// WHEN the same state paints twice, THEN the styled bytes are identical.
#[test]
fn test_ink_paints_the_same_bytes_twice() -> Result<()> {
    // -- Setup & Fixtures
    let status = LoopStatus::new("anthropic/x", Some("reviewer".to_string()));

    // -- Exec
    let first = view_status(&status, None, WIDE, &colored());
    let second = view_status(&status, None, WIDE, &colored());

    // -- Check
    assert_eq!(first, second, "the same state paints the same bytes");
    Ok(())
}

// endregion: --- Contract
