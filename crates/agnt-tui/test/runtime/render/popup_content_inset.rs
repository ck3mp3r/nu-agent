//! The horizontal padding inside popup frames: every centered popup's content
//! starts one column further in than its border, and the shared width helper the
//! arms budget against resolves to the same rect the frame returns.

use ratatui::{Terminal, backend::TestBackend, layout::Rect};

use crate::rendering::theme::TuiTheme;
use crate::runtime::render::frame::{POPUP_CONTENT_INSET, popup_content_rect, popup_content_width};
use crate::runtime::render::render_modal_frame;
use crate::runtime::test_driver::RenderLoopDriver;
use crate::state::ActivePicker;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

/// WHEN a popup draws through `render_modal_frame`, THEN the returned rect SHALL
/// be the popup's content rect: the border columns and the inset columns on each
/// side are excluded, and the shared width helper SHALL name its width.
#[test]
fn test_popup_content_inset_frame_returns_the_padded_rect() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();
    let popup = Rect::new(2, 1, 30, 8);
    let mut terminal = Terminal::new(TestBackend::new(36, 11))?;
    let mut inner = Rect::default();

    // -- Exec
    terminal.draw(|frame| {
        inner = render_modal_frame(frame, popup, "Help", &theme);
    })?;

    // -- Check
    assert_eq!(
        inner,
        popup_content_rect(popup),
        "the frame must return the same content rect the helpers resolve"
    );
    assert_eq!(
        inner.x,
        popup.x + 1 + POPUP_CONTENT_INSET,
        "the content starts past the border column and the inset"
    );
    assert_eq!(
        inner.width,
        popup_content_width(popup.width),
        "the content width is the popup width less both borders and both insets"
    );
    assert_eq!(
        inner.width,
        popup.width - 2 - 2 * POPUP_CONTENT_INSET,
        "the inset is one column per side beyond the border"
    );
    Ok(())
}

/// WHEN the content width helper resolves a popup width, THEN it SHALL equal the
/// width `render_modal_frame` returns for that popup, across the popup width
/// range.
#[test]
fn test_popup_content_inset_width_matches_the_frame_at_every_width() -> Result<()> {
    // -- Exec & Check
    for popup_width in 20u16..=90 {
        let popup = Rect::new(0, 0, popup_width, 6);
        let mut terminal = Terminal::new(TestBackend::new(popup_width, 6))?;
        let theme = TuiTheme::default();
        let mut inner = Rect::default();
        terminal.draw(|frame| {
            inner = render_modal_frame(frame, popup, "Frame", &theme);
        })?;
        assert_eq!(
            inner.width,
            popup_content_width(popup_width),
            "the helper must name the frame's content width at popup width {popup_width}"
        );
    }
    Ok(())
}

/// WHEN a picker renders inside the padded frame, THEN its rows SHALL sit inside
/// the inset content area, with both padding columns left empty.
#[tokio::test]
async fn test_popup_content_inset_leaves_the_padding_columns_empty() -> Result<()> {
    // -- Setup & Fixtures: one model, so the picker renders a single data row.
    let mut driver = RenderLoopDriver::new(120, 30);
    driver.coordinator_mut().state.set_picker_options(
        ActivePicker::Model,
        vec![agnt_runtime::protocol::picker::ModelPickerOption {
            provider: "openai".to_string(),
            model: "gpt-4o".to_string(),
            identity: "openai/gpt-4o".to_string(),
            display: "openai/gpt-4o".to_string(),
            active: true,
            context_window: None,
            max_output: None,
            configured: false,
            provider_display_name: String::new(),
            levels: Vec::new(),
            cost: None,
        }],
    );
    driver
        .coordinator_mut()
        .state
        .picker
        .open(ActivePicker::Model);

    // -- Exec
    driver.advance_with_frame(&[]).await?;

    // -- Check
    let buffer = driver.buffer_text();
    let row = buffer
        .lines()
        .find(|line| line.contains("openai/gpt-4o"))
        .ok_or("should render the model data row")?;
    let glyphs: Vec<char> = row.chars().collect();
    let left_border = glyphs
        .iter()
        .position(|ch| *ch == '│')
        .ok_or("the row must open on the frame border")?;
    let right_border = glyphs
        .iter()
        .rposition(|ch| *ch == '│')
        .ok_or("the row must close on the frame border")?;
    assert_eq!(
        glyphs.get(left_border + 1).copied(),
        Some(' '),
        "the left padding column must stay empty; row: {row:?}"
    );
    assert_ne!(
        glyphs.get(left_border + 2).copied(),
        Some(' '),
        "the content must start past the padding column; row: {row:?}"
    );
    assert_eq!(
        glyphs.get(right_border - 1).copied(),
        Some(' '),
        "the right padding column must stay empty; row: {row:?}"
    );
    Ok(())
}

// endregion: --- Tests
