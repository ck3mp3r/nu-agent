//! The display context the surface keeps current: the tool-body paint width it
//! publishes on construction and on every resize, and the palette a theme commit
//! publishes.
//!
//! Every case hands the coordinator the context handle it would share with the
//! session, then drives the surface path that owns the write.

use super::*;

use crate::interaction::input::{TerminalEvent, TerminalKey, TerminalResize};
use crate::state::{PickerPayload, PickerRenderKind};
use crate::widgets::RatatuiBackend;
use agnt_render::RenderBackend;
use agnt_render::ThemeName;
use agnt_render::transcript::entry::{ToolEntry, TranscriptEntry};
use agnt_render::transcript::ir::{ContentKind, Display, DisplaySection, ToolName};
use agnt_render::transcript::renderer::ItemStatus;
use agnt_runtime::plugin::{DisplayContext, PreviewRefresher};
use agnt_runtime::protocol::events::ToolCall;
use agnt_runtime::tools::handler::ToolSource;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The terminal the coordinator starts on.
const COLUMNS: u16 = 80;
const ROWS: u16 = 24;
/// The columns a resize reports on the same surface.
const RESIZED_COLUMNS: u16 = 132;
/// The tool-entry body budget the frame derives at [`COLUMNS`] with no side
/// pane: 80 columns, less `MAIN_SIDE_MARGIN` on both edges, less the entry
/// list's two-column inset, less the tool lane's four-column gutter, less the
/// two-column right margin.
const BODY_COLUMNS: u16 = COLUMNS - 2 - 2 - 4 - 2;
/// The body budget [`RESIZED_COLUMNS`] derives with no side pane.
const RESIZED_BODY_COLUMNS: u16 = RESIZED_COLUMNS - 2 - 2 - 4 - 2;
/// The terminal width at which this surface shows its side pane.
const SIDE_COLUMNS: u16 = 120;
/// The body budget the 70/30 split derives at [`SIDE_COLUMNS`]: the main pane is
/// 84 columns wide, less the margins, the inset, the gutter and the right
/// margin.
const SIDE_BODY_COLUMNS: u16 = SIDE_COLUMNS * 70 / 100 - 2 - 2 - 4 - 2;
/// The columns a widening resize reports on the surface with a side pane.
const WIDE_COLUMNS: u16 = 160;
/// The body budget the 70/30 split derives at [`WIDE_COLUMNS`].
const WIDE_SIDE_BODY_COLUMNS: u16 = WIDE_COLUMNS * 70 / 100 - 2 - 2 - 4 - 2;
/// The rows a plugin card draws, every one of them the published width wide.
const CARD_ROWS: usize = 3;

// region:    --- Tests

/// WHEN the coordinator starts, THE DisplayContext SHALL hold the width the
/// transcript paints a tool entry's body at; WHEN the terminal resizes, THE
/// context SHALL hold the width the new columns derive and SHALL keep the
/// palette it already published.
#[test]
fn test_runtime_coordinator_resize_publishes_the_painted_width() -> Result<()> {
    // -- Setup & Fixtures: a theme commit so the palette is a known value across
    // the resize.
    let display = DisplayContext::default();
    let mut coordinator = RuntimeCoordinator::from_display(
        COLUMNS,
        ROWS,
        None,
        display.clone(),
        PreviewRefresher::default(),
    );
    coordinator.set_theme(ThemeName::Dracula);
    let palette = palette_value(&ThemeName::Dracula.resolve());

    // -- Check: the width the context holds before any resize.
    assert_eq!(
        display,
        DisplayContext::new(BODY_COLUMNS, palette.clone()),
        "the context must start at the body budget the frame derives"
    );

    // -- Exec
    coordinator.handle_terminal_event(TerminalEvent::Resize(TerminalResize {
        columns: RESIZED_COLUMNS,
        rows: ROWS,
    }));

    // -- Check
    assert_eq!(
        display,
        DisplayContext::new(RESIZED_BODY_COLUMNS, palette),
        "a resize must publish the new body budget and leave the palette alone"
    );
    Ok(())
}

/// WHEN the session commits a theme, THE DisplayContext SHALL hold that theme's
/// resolved palette — on the startup commit, and on the picker's commit.
#[test]
fn test_runtime_coordinator_theme_commit_publishes_the_palette() -> Result<()> {
    // -- Setup & Fixtures: the startup commit, as the CLI drives it before the
    // loop starts.
    let display = DisplayContext::default();
    let mut coordinator = RuntimeCoordinator::from_display(
        COLUMNS,
        ROWS,
        None,
        display.clone(),
        PreviewRefresher::default(),
    );

    // -- Exec: the startup theme, which the CLI drives before the loop starts.
    coordinator.set_theme(ThemeName::Dracula);

    // -- Check: the startup commit published the theme it resolved.
    assert_eq!(
        display,
        DisplayContext::new(BODY_COLUMNS, palette_value(&ThemeName::Dracula.resolve())),
        "the startup commit must publish the theme the session resolved"
    );

    // -- Exec: the picker's commit, and the loop's flush that folds it.
    let picked = commit_picker_theme(&mut coordinator)?;

    // -- Check
    assert_eq!(
        display,
        DisplayContext::new(BODY_COLUMNS, palette_value(&picked.resolve())),
        "a picker commit must publish the palette the user picked"
    );
    Ok(())
}

/// WHEN the frame shows a side pane, THE DisplayContext SHALL hold the budget
/// the split main pane derives — on construction, and again after a resize.
#[test]
fn test_runtime_coordinator_publishes_the_side_pane_split_budget() -> Result<()> {
    // -- Setup & Fixtures: a surface wide enough to show its side pane.
    let display = DisplayContext::default();
    let mut coordinator = RuntimeCoordinator::from_display(
        SIDE_COLUMNS,
        ROWS,
        Some(true),
        display.clone(),
        PreviewRefresher::default(),
    );
    coordinator.set_theme(ThemeName::Dracula);
    let palette = palette_value(&ThemeName::Dracula.resolve());

    // -- Check: the startup width applies the 70/30 split.
    assert_eq!(
        display,
        DisplayContext::new(SIDE_BODY_COLUMNS, palette.clone()),
        "the side pane's main pane narrows the published width"
    );

    // -- Exec
    coordinator.handle_terminal_event(TerminalEvent::Resize(TerminalResize {
        columns: WIDE_COLUMNS,
        rows: ROWS,
    }));

    // -- Check: the same split at the wider terminal.
    assert_eq!(
        display,
        DisplayContext::new(WIDE_SIDE_BODY_COLUMNS, palette),
        "the resize re-derives the split budget"
    );
    Ok(())
}

/// WHEN a transcript entry's text lines are each at most the published width,
/// THE transcript paint SHALL NOT wrap any line into an extra visual row.
#[test]
fn test_runtime_coordinator_published_width_paints_without_folding() -> Result<()> {
    // -- Setup & Fixtures: the surface's context at the startup terminal, and a
    // plugin card whose every row is exactly as wide as the published width.
    let display = DisplayContext::default();
    let mut coordinator = RuntimeCoordinator::from_display(
        COLUMNS,
        ROWS,
        None,
        display.clone(),
        PreviewRefresher::default(),
    );
    coordinator.set_theme(ThemeName::Dracula);

    // -- Check: the published width is the budget the paint path wraps bodies at.
    assert_eq!(
        display,
        DisplayContext::new(BODY_COLUMNS, palette_value(&ThemeName::Dracula.resolve())),
        "the context must publish the width the transcript paints bodies at"
    );

    // -- Exec: the card, measured at the width the paint path gives the entry
    // list.
    let list_width = usize::from(super::paint::transcript_list_columns(COLUMNS, false));
    let rows = RatatuiBackend::new(COLUMNS, ROWS).measure(&plugin_card(BODY_COLUMNS), list_width);

    // -- Check: the call row and the band's two margins, then one row per card
    // row — not the two rows a published-width row would take inside the pane.
    assert_eq!(
        rows,
        1 + 2 + CARD_ROWS,
        "a row at the published width must paint one visual row"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// A plugin card: the identity rail over a preformatted body whose every row is
/// `row_width` cells wide, the way a plugin's `preview` command hands it over.
fn plugin_card(row_width: u16) -> TranscriptEntry {
    let row = "x".repeat(usize::from(row_width));
    let content = vec![row; CARD_ROWS].join("\n");
    TranscriptEntry::Tool(ToolEntry {
        call: ToolCall::new(
            ToolName("write_diagram".to_string()),
            ToolSource::Unknown,
            r#"{"content":"graph TD"}"#,
        ),
        preview: Some(Display {
            title: None,
            sections: vec![DisplaySection {
                label: None,
                kind: ContentKind::Verbatim,
                content,
                stats: None,
            }],
        }),
        result: None,
        status: ItemStatus::Done,
        elapsed_millis: None,
    })
}

/// Open the theme picker, step to another theme, commit it, and fold the loop's
/// flush: the whole path a picker commit takes. Answers the committed theme.
fn commit_picker_theme(coordinator: &mut RuntimeCoordinator) -> Result<ThemeName> {
    let opened = coordinator
        .state
        .execute_shared_ui_action(agnt_runtime::protocol::contracts::SharedUiAction::Themes);
    if !opened {
        return Err("the theme action must open the picker".into());
    }
    press(coordinator, TerminalKey::Down);
    let picked = highlighted_theme(coordinator).ok_or("a row must stay highlighted")?;
    press(coordinator, TerminalKey::Enter);
    coordinator
        .state
        .enqueue_pending_events(&CancelController::default());
    coordinator.publish_committed_theme();
    Ok(picked)
}

/// The theme the open picker's highlighted row names.
fn highlighted_theme(coordinator: &RuntimeCoordinator) -> Option<ThemeName> {
    if coordinator.state.picker.render_kind() != Some(PickerRenderKind::Theme) {
        return None;
    }
    let option = coordinator.state.picker.active_state()?.selected()?;
    match option.payload {
        PickerPayload::Theme => ThemeName::from_name(&option.id),
        _ => None,
    }
}

/// Fold one key through the surface's reducer, as the loop's input arm does.
fn press(coordinator: &mut RuntimeCoordinator, key: TerminalKey) -> bool {
    coordinator
        .state
        .reduce_terminal_event(&TerminalEvent::Key(key), None)
}

// endregion: --- Test Support
