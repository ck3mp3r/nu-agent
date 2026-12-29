//! The dim backdrop a centered popup paints behind itself: every cell outside
//! the popup rect carries the theme's backdrop style, the popup rect keeps its
//! own styles, a closed popup leaves no dim cell behind, and a popup as large
//! as the screen dims nothing.

use ratatui::{
    Terminal,
    backend::TestBackend,
    layout::{Position, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, Paragraph},
};

use super::paint_popup_backdrop;
use crate::rendering::theme::TuiTheme;
use crate::runtime::render::frame::{ModalPanelKind, modal_rect_for_panel};
use crate::runtime::render::{render_modal_frame, render_modal_frame_over};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

const WIDTH: u16 = 20;
const HEIGHT: u16 = 8;

/// A popup that leaves a margin on every side of the fixture screen.
fn centered_popup() -> Rect {
    Rect::new(5, 2, 10, 4)
}

/// The style the fixture paints the transcript behind the popup in.
fn transcript_style() -> Style {
    Style::default().fg(Color::Red)
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN a popup draws through `render_modal_frame`, THEN every cell outside the
/// popup rect SHALL carry the theme's backdrop style and keep the glyph and ink
/// the transcript painted on it.
#[test]
fn test_popup_backdrop_dims_every_cell_outside_the_popup() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();
    let screen = Rect::new(0, 0, WIDTH, HEIGHT);
    let popup = centered_popup();
    let transcript = transcript_style();
    let transcript_fg = transcript
        .fg
        .ok_or("the transcript style names a foreground")?;
    let mut terminal = Terminal::new(TestBackend::new(WIDTH, HEIGHT))?;

    // -- Exec
    terminal.draw(|frame| {
        frame.render_widget(Paragraph::new("transcript").style(transcript), screen);
        render_modal_frame(frame, popup, "Help", &theme);
    })?;
    let buffer = terminal.backend().buffer();

    // -- Check
    let backdrop = theme.popup_backdrop();
    assert!(
        backdrop.add_modifier.contains(Modifier::DIM),
        "the theme's backdrop dims: {backdrop:?}"
    );
    let mut dimmed = 0usize;
    for y in screen.top()..screen.bottom() {
        for x in screen.left()..screen.right() {
            if popup.contains(Position::new(x, y)) {
                continue;
            }
            let cell = &buffer[(x, y)];
            assert!(
                cell.modifier.contains(backdrop.add_modifier),
                "the cell ({x}, {y}) outside the popup carries the theme's backdrop style: {cell:?}"
            );
            assert_eq!(
                cell.bg, theme.base,
                "the backdrop paints the theme's base surface at ({x}, {y}): {cell:?}"
            );
            assert_eq!(
                cell.fg, transcript_fg,
                "the backdrop keeps the transcript ink at ({x}, {y}): {cell:?}"
            );
            dimmed += 1;
        }
    }
    assert_eq!(
        dimmed,
        usize::from(WIDTH * HEIGHT - popup.width * popup.height),
        "the backdrop paints every cell outside the popup and no other"
    );
    assert_eq!(
        buffer[(0, 0)].symbol(),
        "t",
        "a dimmed cell keeps the transcript glyph it was painted with"
    );
    Ok(())
}

/// WHEN the backdrop paints a screen, THEN it SHALL NOT alter the styles inside
/// the popup rect.
#[test]
fn test_popup_backdrop_leaves_cells_inside_the_popup_untouched() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();
    let screen = Rect::new(0, 0, WIDTH, HEIGHT);
    let popup = centered_popup();
    let mut terminal = Terminal::new(TestBackend::new(WIDTH, HEIGHT))?;

    // -- Exec
    terminal.draw(|frame| {
        frame.render_widget(Block::default().style(transcript_style()), screen);
        paint_popup_backdrop(frame, popup, theme.popup_backdrop());
    })?;
    let buffer = terminal.backend().buffer();

    // -- Check
    for y in popup.top()..popup.bottom() {
        for x in popup.left()..popup.right() {
            let cell = &buffer[(x, y)];
            assert!(
                !cell.modifier.contains(Modifier::DIM),
                "the cell ({x}, {y}) inside the popup keeps its style: {cell:?}"
            );
            assert_eq!(
                cell.fg,
                transcript_style()
                    .fg
                    .ok_or("the fixture style names a foreground")?,
                "the cell ({x}, {y}) inside the popup keeps its ink: {cell:?}"
            );
            assert_eq!(
                cell.bg,
                Color::Reset,
                "the cell ({x}, {y}) inside the popup keeps the background it had: {cell:?}"
            );
        }
    }
    assert!(
        buffer[(0, 0)].modifier.contains(Modifier::DIM),
        "the cell outside the popup carries the backdrop style"
    );
    assert_eq!(
        buffer[(0, 0)].bg,
        theme.base,
        "the cell outside the popup carries the backdrop background"
    );
    Ok(())
}

/// WHEN the popup closes, THEN the buffer for the next frame SHALL contain no
/// dim-styled cell.
#[test]
fn test_popup_backdrop_leaves_no_dim_cell_after_the_popup_closes() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();
    let screen = Rect::new(0, 0, WIDTH, HEIGHT);
    let popup = centered_popup();
    let transcript = transcript_style();
    let mut terminal = Terminal::new(TestBackend::new(WIDTH, HEIGHT))?;
    terminal.draw(|frame| {
        frame.render_widget(Paragraph::new("transcript").style(transcript), screen);
        render_modal_frame(frame, popup, "Help", &theme);
    })?;

    // -- Exec: the popup is gone, the same transcript paints the next frame.
    terminal.draw(|frame| {
        frame.render_widget(Paragraph::new("transcript").style(transcript), screen);
    })?;
    let buffer = terminal.backend().buffer();

    // -- Check
    for y in screen.top()..screen.bottom() {
        for x in screen.left()..screen.right() {
            let cell = &buffer[(x, y)];
            assert!(
                !cell.modifier.contains(Modifier::DIM),
                "the cell ({x}, {y}) of the next frame is free of the backdrop style: {cell:?}"
            );
            assert_eq!(
                cell.bg,
                Color::Reset,
                "the cell ({x}, {y}) of the next frame is free of the backdrop background: {cell:?}"
            );
        }
    }
    Ok(())
}

/// IF the popup fills the screen, THEN the backdrop SHALL paint zero cells and
/// drawing the popup SHALL NOT panic.
#[test]
fn test_popup_backdrop_dims_nothing_when_the_popup_fills_the_screen() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();
    let screen = Rect::new(0, 0, WIDTH, HEIGHT);
    let mut terminal = Terminal::new(TestBackend::new(WIDTH, HEIGHT))?;

    // -- Exec
    terminal.draw(|frame| {
        frame.render_widget(Block::default().style(transcript_style()), screen);
        paint_popup_backdrop(frame, screen, theme.popup_backdrop());
    })?;
    let bare = terminal.backend().buffer().clone();
    terminal.draw(|frame| {
        frame.render_widget(Block::default().style(transcript_style()), screen);
        render_modal_frame(frame, screen, "Help", &theme);
    })?;
    let framed = terminal.backend().buffer();

    // -- Check
    for y in screen.top()..screen.bottom() {
        for x in screen.left()..screen.right() {
            assert!(
                !bare[(x, y)].modifier.contains(Modifier::DIM),
                "a screen-sized popup dims no cell at ({x}, {y}): {:?}",
                bare[(x, y)]
            );
            assert_eq!(
                bare[(x, y)].bg,
                Color::Reset,
                "a screen-sized popup paints no background at ({x}, {y}): {:?}",
                bare[(x, y)]
            );
            assert!(
                !framed[(x, y)].modifier.contains(Modifier::DIM),
                "the screen-sized popup's frame carries no backdrop style at ({x}, {y}): {:?}",
                framed[(x, y)]
            );
        }
    }
    Ok(())
}

/// WHEN any centered popup kind draws through `render_modal_frame`, THEN every
/// cell outside its rect SHALL carry the backdrop style.
#[test]
fn test_popup_backdrop_covers_every_modal_panel_kind() -> Result<()> {
    // -- Setup & Fixtures
    const SWEEP_WIDTH: u16 = 120;
    const SWEEP_HEIGHT: u16 = 30;
    let kinds = [
        ModalPanelKind::CommandPalette,
        ModalPanelKind::Help,
        ModalPanelKind::Status,
        ModalPanelKind::Mcps,
        ModalPanelKind::Plugins,
        ModalPanelKind::Skills,
        ModalPanelKind::Models,
        ModalPanelKind::ModelLevels,
        ModalPanelKind::Agents,
        ModalPanelKind::Sessions,
        ModalPanelKind::Themes,
        ModalPanelKind::Tools,
    ];

    // -- Exec & Check
    for kind in kinds {
        let theme = TuiTheme::default();
        let screen = Rect::new(0, 0, SWEEP_WIDTH, SWEEP_HEIGHT);
        let popup = modal_rect_for_panel(screen, kind, None);
        let mut terminal = Terminal::new(TestBackend::new(SWEEP_WIDTH, SWEEP_HEIGHT))?;
        terminal.draw(|frame| {
            frame.render_widget(Block::default().style(transcript_style()), screen);
            render_modal_frame(frame, popup, "Panel", &theme);
        })?;
        let buffer = terminal.backend().buffer();
        let dimmed = (screen.top()..screen.bottom())
            .flat_map(|y| (screen.left()..screen.right()).map(move |x| (x, y)))
            .filter(|&(x, y)| !popup.contains(Position::new(x, y)))
            .filter(|&(x, y)| buffer[(x, y)].modifier.contains(Modifier::DIM))
            .count();
        assert_eq!(
            dimmed,
            usize::from(SWEEP_WIDTH * SWEEP_HEIGHT - popup.width * popup.height),
            "{kind:?} dims every cell outside its {popup:?} popup"
        );
    }
    Ok(())
}

/// WHEN a popup frame draws over one region, THEN only that region SHALL dim:
/// every cell of it outside the popup carries the backdrop style, the cells
/// under it keep their own style, and the popup rect stays undimmed.
#[test]
fn test_popup_backdrop_over_a_region_dims_that_region_alone() -> Result<()> {
    // -- Setup & Fixtures: a transcript band above a composer band, and a list
    // popup that reaches across both.
    let theme = TuiTheme::default();
    let screen = Rect::new(0, 0, WIDTH, HEIGHT);
    let transcript = Rect::new(0, 0, WIDTH, 5);
    let popup = Rect::new(2, 2, 10, 4);
    let mut terminal = Terminal::new(TestBackend::new(WIDTH, HEIGHT))?;

    // -- Exec
    terminal.draw(|frame| {
        frame.render_widget(Block::default().style(transcript_style()), screen);
        render_modal_frame_over(frame, popup, "Commands", &theme, transcript);
    })?;
    let buffer = terminal.backend().buffer();

    // -- Check: the transcript dims outside the popup, and nowhere else does.
    for y in screen.top()..screen.bottom() {
        for x in screen.left()..screen.right() {
            let dim = buffer[(x, y)].modifier.contains(Modifier::DIM);
            let position = Position::new(x, y);
            let expected = transcript.contains(position) && !popup.contains(position);
            assert_eq!(
                dim, expected,
                "the cell ({x}, {y}) dims exactly when it sits in the transcript outside the popup"
            );
        }
    }
    Ok(())
}

// endregion: --- Tests
