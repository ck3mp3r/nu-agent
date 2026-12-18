//! The chrome colour oracle: the ink the pane paints a frame in and the ink the
//! drawer resolves for the same state.
//!
//! The pane paints its chrome through `TuiTheme`'s styles, the drawer through the
//! shared `agnt_render::Theme`'s slots — a [`StyleHint`] role where the vocabulary has
//! one — and both are translations of that one theme. This oracle drives the pane's
//! real render loop, reads the ink the frame cells of its bottom box carry, and
//! compares it, the foreground colour and the modifier set, against the drawer's
//! answer for the same state.
//!
//! The comparison is the transcript colour oracle's shape applied to chrome, and it
//! carries the same blind spots, stated rather than assumed away. The escape layout is
//! not compared: the drawer's side is read as the ink a slot or a role names, and only
//! the colour and the modifiers are weighed. The theme is compared as an identity,
//! never as palette contents: both surfaces resolve the same `Theme`, so a palette
//! change moves them together.
//!
//! The drawer's half of each fixture is pinned where its frame is drawn: `agnt-tty`'s
//! ink goldens render the composer and the gate card and assert which role every rule
//! and side wears. So the role named here is the role those views resolve, and a drift
//! on either surface fails one of the two tests.
//!
//! FRAMELESS BY RULING — the drawer draws no frame around its tables. The pane's
//! pickers and info panels are modal frames: a cleared rect floated over the
//! transcript, titled, and bottom-pinned, so the border is what separates the popup
//! from the rows behind it. The drawer's overlay is no rect: it is rows in the live
//! block, bottom-anchored where the composer stood, over the pane's own background,
//! and it already answers the modal's interior row for row — the query line, the
//! hint, the column names, the table, the footer. A frame there would delimit nothing,
//! and it would cost two columns of every table budget the drawer's
//! `tty_loop/view/selector/` submodules resolve. The modal border's slot is
//! pinned below all the same, so the ink a frame would wear is named once instead
//! of left to the next surface to decide.

use crate::rendering::theme::TuiTheme;
use crate::runtime::render::render_modal_frame;
use crate::runtime::test_driver::{DriveEvent, RenderLoopDriver};
use crate::state::PaneFocus;

use agnt_render::Theme;
use agnt_render::transcript::ir::{SpanInk, StyleHint};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::layout::Rect;
use ratatui::style::{Color as TerminalColor, Modifier, Style};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The surface every fixture is measured at: wide enough that the bottom box's
/// top border is one unbroken rule.
const COLUMNS: u16 = 120;
const ROWS: u16 = 30;

// endregion: --- Fixtures

// region:    --- Frames

/// WHEN the input holds the focus, THEN the pane's composer border and the role the
/// drawer's composer frame resolves SHALL name the same ink, colour and modifiers.
#[tokio::test]
async fn test_chrome_colour_composer_frame_wears_the_focused_border_ink() -> Result<()> {
    // -- Setup & Fixtures
    let mut driver = RenderLoopDriver::new(COLUMNS, ROWS);
    driver.advance_with_frame(&[]).await?;
    let shared = shared_theme(&driver);

    // -- Exec
    let painted = composer_border(&driver)?;

    // -- Check
    assert_same_ink(
        painted,
        &StyleHint::Focus,
        &shared,
        "the focused composer frame",
    )?;
    Ok(())
}

/// WHEN an ask stands in the composer's place, THEN the pane still paints that box as
/// the input frame — the ask's keys are what takes the keys — and the drawer's gate
/// card SHALL wear the same ink the composer frame wears.
#[tokio::test]
async fn test_chrome_colour_gate_card_wears_the_border_ink_of_the_box_it_stands_in() -> Result<()> {
    // -- Setup & Fixtures
    let mut driver = RenderLoopDriver::new(COLUMNS, ROWS);
    let request_id =
        agnt_runtime::protocol::events::RequestId::from_minted("perm-0000000000000021");
    driver
        .advance_with_frame(&[DriveEvent::Permission(Box::new(gate_requested(
            &request_id,
        )))])
        .await?;
    let shared = shared_theme(&driver);

    // -- Exec
    let painted = composer_border(&driver)?;

    // -- Check
    assert!(
        driver.state().permission.has_prompt(),
        "the fixture opens the ask the card answers"
    );
    let painted_rows = driver.buffer_text();
    assert!(
        painted_rows.contains("allow once"),
        "the box paints the ask's decision keys: {painted_rows}"
    );
    assert_same_ink(painted, &StyleHint::Focus, &shared, "the gate card's frame")?;
    Ok(())
}

/// WHEN the transcript holds the focus, THEN the pane's composer border SHALL wear
/// the shared chrome slot: the one name for a frame whose block does not take the
/// keys.
#[tokio::test]
async fn test_chrome_colour_unfocused_composer_frame_wears_the_shared_chrome_slot() -> Result<()> {
    // -- Setup & Fixtures
    let mut driver = RenderLoopDriver::new(COLUMNS, ROWS);
    driver.coordinator_mut().state.scroll.pane_focus = PaneFocus::Transcript;
    driver.coordinator_mut().mark_render_needed();
    driver.advance_with_frame(&[]).await?;
    let shared = shared_theme(&driver);

    // -- Exec
    let painted = composer_border(&driver)?;

    // -- Check
    assert_same(
        painted,
        filled(shared.subtle_meta),
        "the unfocused composer frame",
    )
}

/// WHEN a popup floats over the transcript, THEN its modal frame SHALL wear the same
/// shared chrome slot: the drawer draws no frame for that block, so this is the ink a
/// drawer frame would take.
#[test]
fn test_chrome_colour_modal_frame_wears_the_shared_chrome_slot() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();
    let shared = Theme::from(&theme.palette);
    let mut terminal = Terminal::new(TestBackend::new(10, 5))?;

    // -- Exec
    terminal.draw(|frame| {
        render_modal_frame(frame, Rect::new(0, 0, 10, 5), "Models", &theme);
    })?;
    let painted = terminal.backend().buffer()[(0, 0)].style();

    // -- Check
    assert_same(painted, filled(shared.subtle_meta), "the modal frame")
}

// endregion: --- Frames

// region:    --- Slots

/// WHEN either theme is read, THEN its frame styles SHALL be the shared theme's own
/// slots: one name per chrome state, so no surface decides a shared role's colour.
#[test]
fn test_chrome_colour_both_themes_read_the_frame_slots_from_one_theme() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();
    let shared = Theme::from(&theme.palette);

    // -- Exec & Check
    assert_eq!(
        theme.focus,
        filled(shared.focus),
        "the pane's focused border is the shared focus slot, unmodified"
    );
    assert_eq!(
        theme.subtle_meta,
        filled(shared.subtle_meta),
        "the pane's unfocused border is the shared chrome slot, unmodified"
    );
    Ok(())
}

// endregion: --- Slots

// region:    --- Support

/// The theme both surfaces resolve for this frame.
fn shared_theme(driver: &RenderLoopDriver) -> Theme {
    Theme::from(&driver.coordinator().theme.palette)
}

/// The ink the bottom box's top border cell is painted with, read from the cell one
/// column in — the rule between the corner glyphs.
fn composer_border(driver: &RenderLoopDriver) -> Result<Style> {
    let top = driver
        .buffer_text()
        .lines()
        .position(|row| row.contains('╭'))
        .ok_or("the frame paints a top border")?;
    Ok(driver.cell_style_at(1, u16::try_from(top)?))
}

/// The ink a resolved span role names, as the terminal style that paints it.
fn style_of(role: &StyleHint, theme: &Theme) -> Style {
    let ink: SpanInk = role.ink(theme, theme.text);
    let mut style = filled(ink.fg);
    if ink.bold {
        style = style.add_modifier(Modifier::BOLD);
    }
    if ink.italic {
        style = style.add_modifier(Modifier::ITALIC);
    }
    if ink.underline {
        style = style.add_modifier(Modifier::UNDERLINED);
    }
    style
}

/// A slot colour as the terminal style that paints it alone: the foreground, no
/// modifier.
fn filled(color: agnt_render::Color) -> Style {
    Style::default().fg(TerminalColor::Rgb(color.r, color.g, color.b))
}

/// Both surfaces name `role`'s ink for `what`: the same foreground colour and the
/// same modifier set the drawer's role resolves, none of them DIM.
fn assert_same_ink(painted: Style, role: &StyleHint, theme: &Theme, what: &str) -> Result<()> {
    assert_same(painted, style_of(role, theme), what)
}

/// Both surfaces name the same ink for `what`: the foreground colour and the modifier
/// set, and no DIM on either side.
fn assert_same(painted: Style, named: Style, what: &str) -> Result<()> {
    assert_eq!(
        painted.fg, named.fg,
        "{what}: the pane paints {painted:?}, the drawer names {named:?}"
    );
    assert_eq!(
        painted.add_modifier, named.add_modifier,
        "{what}: the pane's modifiers are {painted:?}, the drawer's are {named:?}"
    );
    assert!(
        !painted.add_modifier.contains(Modifier::DIM),
        "{what} is DIM-free on both surfaces: {painted:?}"
    );
    Ok(())
}

/// The gate's opening beat, naming the request it opens.
fn gate_requested(
    request_id: &agnt_runtime::protocol::events::RequestId,
) -> agnt_runtime::protocol::events::PermissionRecord {
    agnt_runtime::protocol::events::PermissionRecord::Requested {
        request_id: request_id.clone(),
        call: agnt_runtime::protocol::events::ToolCall::new(
            agnt_render::transcript::ir::ToolName("nu".to_string()),
            agnt_runtime::tools::handler::ToolSource::Builtin,
            "{}",
        ),
        rule_identity: "global:*".to_string(),
        scope: "global".to_string(),
        pattern: "*".to_string(),
        target_field: None,
        mode: None,
        summary: "{}".to_string(),
        shows_preview: false,
        preview: None,
    }
}

// endregion: --- Support
