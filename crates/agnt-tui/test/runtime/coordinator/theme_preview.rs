//! The theme picker's live preview: while the picker is open the frame paints
//! the highlighted theme, and the commit path stays the only writer.
//!
//! The preview is derived at the render seam, never stored: every pin here
//! reads the painted buffer's background, which the frame composition takes
//! from the theme it resolved for that frame.

use super::*;

use crate::interaction::input::{TerminalEvent, TerminalKey};
use crate::state::{PickerPayload, PickerRenderKind};
use agnt_runtime::protocol::contracts::SharedUiAction;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::Color;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The surface the frames paint onto.
const COLUMNS: u16 = 80;
const ROWS: u16 = 24;

/// WHEN the highlight moves across the theme rows, THE next frame SHALL paint
/// the highlighted theme, and the active theme SHALL stay unchanged.
#[test]
fn test_runtime_coordinator_theme_picker_previews_the_highlighted_theme() -> Result<()> {
    // -- Setup & Fixtures: the frame under the active theme, before any picker
    // opens, so the popup's own palette flips with the preview.
    let active = ThemeName::default().resolve();
    let mut coordinator = RuntimeCoordinator::new(COLUMNS, ROWS, None);
    let mut terminal = Terminal::new(TestBackend::new(COLUMNS, ROWS))?;
    paint(&mut coordinator, &mut terminal)?;
    let painted_before = backgrounds(
        terminal.backend().buffer(),
        crate::test_support::terminal_color(active.bg),
    );

    // -- Exec: open the picker on the active row, then step the highlight down.
    open_theme_picker(&mut coordinator)?;
    paint(&mut coordinator, &mut terminal)?;
    let highlighted_on_open = highlighted_theme(&coordinator);
    let painted_on_open = backgrounds(
        terminal.backend().buffer(),
        crate::test_support::terminal_color(active.bg),
    );
    press(&mut coordinator, TerminalKey::Down);
    let candidate = highlighted_theme(&coordinator).ok_or("a row must stay highlighted")?;
    let candidate_theme = candidate.resolve();
    paint(&mut coordinator, &mut terminal)?;
    let painted_on_candidate = backgrounds(
        terminal.backend().buffer(),
        crate::test_support::terminal_color(candidate_theme.bg),
    );
    let active_after_move = backgrounds(
        terminal.backend().buffer(),
        crate::test_support::terminal_color(active.bg),
    );

    // -- Check: the first preview equals the running theme, the step follows the
    // highlight, and neither the active theme nor the persist queue moved.
    assert_eq!(
        highlighted_on_open,
        Some(ThemeName::default()),
        "opening the picker must highlight the active theme"
    );
    assert!(
        painted_before > 0 && painted_on_open > 0,
        "the frame must paint the active theme's base before and on open; before: {painted_before}, open: {painted_on_open}"
    );
    assert!(
        painted_on_candidate > 0,
        "the frame must paint the highlighted theme's base; none of {} cells did",
        COLUMNS as usize * ROWS as usize
    );
    assert_eq!(
        active_after_move, 0,
        "the preview must paint nothing of the active theme's base"
    );
    assert_eq!(
        coordinator.state.theme.base,
        crate::test_support::terminal_color(active.bg),
        "the preview must not write the active theme"
    );
    assert_eq!(
        coordinator.state.theme_name,
        ThemeName::default(),
        "the preview must not write the active theme name"
    );
    assert_eq!(
        coordinator.state.theme_persist_request(),
        None,
        "a preview must queue no persistence"
    );
    Ok(())
}

/// WHEN the theme picker closes without commit, THE next frame SHALL CONTINUE to
/// paint the previously active theme.
#[test]
fn test_runtime_coordinator_theme_picker_cancel_restores_the_active_theme() -> Result<()> {
    // -- Setup & Fixtures: a preview of a theme that is not the active one.
    let active = ThemeName::default().resolve();
    let mut coordinator = RuntimeCoordinator::new(COLUMNS, ROWS, None);
    let mut terminal = Terminal::new(TestBackend::new(COLUMNS, ROWS))?;
    open_theme_picker(&mut coordinator)?;
    press(&mut coordinator, TerminalKey::Down);
    let previewed = highlighted_theme(&coordinator).ok_or("a row must stay highlighted")?;
    paint(&mut coordinator, &mut terminal)?;
    let painted_while_previewing = backgrounds(
        terminal.backend().buffer(),
        crate::test_support::terminal_color(previewed.resolve().bg),
    );

    // -- Exec: Esc closes the picker, then the next frame paints.
    press(&mut coordinator, TerminalKey::Esc);
    paint(&mut coordinator, &mut terminal)?;

    // -- Check: the active theme is back, the previewed one is gone.
    assert_eq!(
        coordinator.state.picker.render_kind(),
        None,
        "Esc must close the picker"
    );
    assert!(
        painted_while_previewing > 0,
        "the fixture must paint the previewed theme's base"
    );
    assert!(
        backgrounds(
            terminal.backend().buffer(),
            crate::test_support::terminal_color(active.bg)
        ) > 0,
        "the restored frame must paint the active theme's base"
    );
    assert_eq!(
        backgrounds(
            terminal.backend().buffer(),
            crate::test_support::terminal_color(previewed.resolve().bg)
        ),
        0,
        "a cancelled preview must leave no cell of the previewed theme's base"
    );
    Ok(())
}

/// WHEN Enter commits the highlighted theme, THE existing commit path SHALL
/// activate it, close the picker, and queue its persistence.
#[test]
fn test_runtime_coordinator_theme_picker_commit_activates_the_highlighted_theme() -> Result<()> {
    // -- Setup & Fixtures: the picker open on a row that is not the active theme.
    let mut coordinator = RuntimeCoordinator::new(COLUMNS, ROWS, None);
    let mut terminal = Terminal::new(TestBackend::new(COLUMNS, ROWS))?;
    open_theme_picker(&mut coordinator)?;
    press(&mut coordinator, TerminalKey::Down);
    let (picked, picked_row_id) =
        highlighted_theme_row(&coordinator).ok_or("a row must stay highlighted")?;

    // -- Exec: Enter submits, then the loop's flush folds the queued switch.
    press(&mut coordinator, TerminalKey::Enter);
    let cancel_controller = CancelController::default();
    coordinator.state.enqueue_pending_events(&cancel_controller);
    paint(&mut coordinator, &mut terminal)?;

    // -- Check: the picker closed, the picked theme is active, and the commit
    // queued exactly its own name for the command layer.
    assert_eq!(
        coordinator.state.picker.render_kind(),
        None,
        "Enter must close the picker"
    );
    assert_eq!(
        coordinator.state.theme_name, picked,
        "the commit must activate the highlighted theme"
    );
    assert_eq!(
        coordinator.state.theme.base,
        crate::test_support::terminal_color(picked.resolve().bg),
        "the active theme must resolve the committed name"
    );
    assert_eq!(
        coordinator.state.theme_persist_request(),
        Some(picked_row_id.as_str()),
        "the commit must queue the picked row's name for persistence"
    );
    assert!(
        backgrounds(
            terminal.backend().buffer(),
            crate::test_support::terminal_color(picked.resolve().bg)
        ) > 0,
        "the committed frame must paint the committed theme's base"
    );
    assert_eq!(
        backgrounds(
            terminal.backend().buffer(),
            crate::test_support::terminal_color(ThemeName::default().resolve().bg)
        ),
        0,
        "the committed frame must paint nothing of the previous theme's base"
    );
    Ok(())
}

// region:    --- Test Support

/// Open the theme picker the way the `/theme` action does.
fn open_theme_picker(coordinator: &mut RuntimeCoordinator) -> Result<()> {
    let changed = coordinator
        .state
        .execute_shared_ui_action(SharedUiAction::Themes);
    if !changed {
        return Err("the theme action must open the picker".into());
    }
    Ok(())
}

/// The theme the open picker's highlighted row names, and the row's own id —
/// the name the commit path forwards for persistence.
fn highlighted_theme_row(coordinator: &RuntimeCoordinator) -> Option<(ThemeName, String)> {
    if coordinator.state.picker.render_kind() != Some(PickerRenderKind::Theme) {
        return None;
    }
    let option = coordinator.state.picker.active_state()?.selected()?;
    match option.payload {
        PickerPayload::Theme => ThemeName::from_name(&option.id).map(|name| (name, option.id)),
        _ => None,
    }
}

/// The theme the open picker's highlighted row names.
fn highlighted_theme(coordinator: &RuntimeCoordinator) -> Option<ThemeName> {
    Some(highlighted_theme_row(coordinator)?.0)
}

/// Fold one key through the surface's reducer, as the loop's input arm does.
/// Returns whether the key changed what the frame draws.
fn press(coordinator: &mut RuntimeCoordinator, key: TerminalKey) -> bool {
    let event = TerminalEvent::Key(key);
    coordinator.state.reduce_terminal_event(&event, None)
}

/// Raise a full frame, then paint it: the loop's state-change path.
fn paint(coordinator: &mut RuntimeCoordinator, terminal: &mut Terminal<TestBackend>) -> Result<()> {
    coordinator.mark_render_needed();
    coordinator.last_render_at = Instant::now() - Duration::from_millis(100);
    coordinator.render_if_needed(&mut Some(terminal))?;
    Ok(())
}

/// How many cells of `buffer` carry `color` as their background.
fn backgrounds(buffer: &Buffer, color: Color) -> usize {
    buffer
        .content
        .iter()
        .filter(|cell| cell.style().bg == Some(color))
        .count()
}

// endregion: --- Test Support
