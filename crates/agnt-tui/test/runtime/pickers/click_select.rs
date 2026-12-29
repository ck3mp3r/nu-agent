//! Click-to-select inside the modal pickers, driven through the real render
//! loop: the frame publishes the painted table's rows, and a left press on one
//! moves the picker's selection onto the option that row paints.

use super::*;

use crate::interaction::input::TerminalEvent;
use crate::runtime::render::frame::popup_content_rect;
use crate::runtime::test_driver::DriveEvent;
use crate::state::PickerRenderKind;

// region:    --- Fixtures

/// One agent picker option carrying `name` as its label.
fn agent_option(name: &str) -> agnt_runtime::protocol::picker::AgentPickerOption {
    agnt_runtime::protocol::picker::AgentPickerOption {
        name: name.to_string(),
        description: None,
        display: name.to_string(),
        builtin: false,
    }
}

/// One model picker option under `provider`.
fn model_option(
    provider: &str,
    model: &str,
    provider_display_name: &str,
) -> agnt_runtime::protocol::picker::ModelPickerOption {
    agnt_runtime::protocol::picker::ModelPickerOption {
        provider: provider.to_string(),
        model: model.to_string(),
        identity: format!("{provider}/{model}"),
        display: format!("{provider}/{model}"),
        active: false,
        context_window: None,
        max_output: None,
        configured: false,
        provider_display_name: provider_display_name.to_string(),
        levels: Vec::new(),
        cost: None,
    }
}

/// Sends a left press at the screen cell through the real render loop.
async fn click_cell(driver: &mut RenderLoopDriver, column: u16, row: u16) -> Result<()> {
    driver
        .advance(&[DriveEvent::Key(TerminalEvent::Press {
            column,
            row,
            shift: false,
        })])
        .await
}

/// The first painted row inside the picker's popup content that carries `needle`.
fn body_row_with(driver: &RenderLoopDriver, needle: &str) -> Result<u16> {
    let popup = rendered_popup(driver).ok_or("should render the picker popup")?;
    let inner = popup_content_rect(popup);
    let text = driver.buffer_text();
    let rows: Vec<&str> = text.lines().collect();
    rows.iter()
        .enumerate()
        .skip(usize::from(inner.y))
        .take(usize::from(inner.height))
        .find(|(_, line)| line.contains(needle))
        .and_then(|(row, _)| u16::try_from(row).ok())
        .ok_or_else(|| format!("should paint {needle:?} inside the popup").into())
}

/// The open picker's selection index.
fn selected_index(driver: &RenderLoopDriver) -> Result<usize> {
    Ok(driver
        .state()
        .picker
        .active_state()
        .ok_or("should have an open picker")?
        .selection)
}

/// The painted row at screen `row`.
fn painted_row(driver: &RenderLoopDriver, row: u16) -> Result<String> {
    driver
        .buffer_text()
        .lines()
        .nth(usize::from(row))
        .map(str::to_string)
        .ok_or_else(|| format!("should paint screen row {row}").into())
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN a left click lands on a data row inside an open picker popup, THEN the
/// picker selection SHALL move to that row and the frame SHALL repaint it.
#[tokio::test]
async fn test_picker_click_selects_the_clicked_agent_row() -> Result<()> {
    // -- Setup & Fixtures
    let mut driver = RenderLoopDriver::new(120, 30);
    driver.coordinator_mut().state.set_picker_options(
        ActivePicker::Agent,
        vec![
            agent_option("alpha"),
            agent_option("beta"),
            agent_option("gamma"),
        ],
    );
    driver
        .coordinator_mut()
        .state
        .picker
        .open(ActivePicker::Agent);
    driver.advance_with_frame(&[]).await?;
    assert_eq!(selected_index(&driver)?, 0);

    // -- Exec: a click on the third agent's row.
    let popup = rendered_popup(&driver).ok_or("should render the picker popup")?;
    let row = body_row_with(&driver, "gamma")?;
    click_cell(&mut driver, popup.x + 4, row).await?;

    // -- Check: the selection moved and the highlight follows it.
    assert_eq!(
        selected_index(&driver)?,
        2,
        "the clicked row becomes the selection"
    );
    let clicked = painted_row(&driver, row)?;
    assert!(
        clicked.contains('❯'),
        "the clicked row carries the highlight: {clicked:?}"
    );
    Ok(())
}

/// WHEN a left click lands on a provider head row, THEN the selection SHALL stay
/// where it was; a click on the row under it still selects.
#[tokio::test]
async fn test_picker_click_on_a_section_head_keeps_the_selection() -> Result<()> {
    // -- Setup & Fixtures: two providers, so each opens with a head row.
    let mut driver = RenderLoopDriver::new(120, 30);
    driver.coordinator_mut().state.set_picker_options(
        ActivePicker::Model,
        vec![
            model_option("openai", "gpt-4o", "OpenAI"),
            model_option("anthropic", "claude", "Anthropic"),
        ],
    );
    driver
        .coordinator_mut()
        .state
        .picker
        .open(ActivePicker::Model);
    driver.advance_with_frame(&[]).await?;
    assert_eq!(selected_index(&driver)?, 0);

    // -- Exec: a click on the second provider's head row.
    let popup = rendered_popup(&driver).ok_or("should render the picker popup")?;
    let head_row = body_row_with(&driver, "OpenAI")?;
    click_cell(&mut driver, popup.x + 4, head_row).await?;

    // -- Check: a head row selects nothing.
    assert_eq!(
        selected_index(&driver)?,
        0,
        "a section head keeps the selection"
    );

    // -- Exec: a click on the data row under that head.
    let data_row = body_row_with(&driver, "openai/gpt-4o")?;
    click_cell(&mut driver, popup.x + 4, data_row).await?;

    // -- Check: the data row selects its option.
    let selected = driver
        .state()
        .picker
        .active_state()
        .ok_or("should have an open picker")?
        .selected()
        .ok_or("should have a selected option")?;
    assert_eq!(
        selected.display, "openai/gpt-4o",
        "the row under the head selects its option"
    );
    Ok(())
}

/// WHEN a left click lands outside the open picker popup, THEN the picker SHALL
/// keep its selection and its open state, as it did before any click handling.
#[tokio::test]
async fn test_picker_click_outside_the_popup_leaves_the_picker_open() -> Result<()> {
    // -- Setup & Fixtures
    let mut driver = RenderLoopDriver::new(120, 30);
    driver.coordinator_mut().state.set_picker_options(
        ActivePicker::Agent,
        vec![agent_option("alpha"), agent_option("beta")],
    );
    driver
        .coordinator_mut()
        .state
        .picker
        .open(ActivePicker::Agent);
    driver.advance_with_frame(&[]).await?;

    // -- Exec: a press above the centered popup.
    let popup = rendered_popup(&driver).ok_or("should render the picker popup")?;
    let outside_row = popup.y.saturating_sub(1);
    click_cell(&mut driver, 1, outside_row).await?;

    // -- Check
    assert!(
        driver.state().picker.active().is_some(),
        "the picker stays open on an outside press"
    );
    assert_eq!(selected_index(&driver)?, 0);
    Ok(())
}

/// WHEN the picker table has scrolled, THEN a click on the painted row SHALL
/// select the option that row prints, not the option at the table's row index.
#[tokio::test]
async fn test_picker_click_selects_the_painted_row_of_a_scrolled_table() -> Result<()> {
    // -- Setup & Fixtures: thirty models, the last one selected, so the table
    // scrolls to keep the tail in view.
    let mut driver = RenderLoopDriver::new(120, 30);
    driver.coordinator_mut().state.set_picker_options(
        ActivePicker::Model,
        (0..30)
            .map(|idx| model_option("openrouter", &format!("model-{idx}"), "OpenRouter"))
            .collect(),
    );
    driver
        .coordinator_mut()
        .state
        .picker
        .open(ActivePicker::Model);
    if let Some(state) = driver.coordinator_mut().state.picker.active_state_mut() {
        state.selection = 29;
    }
    driver.advance_with_frame(&[]).await?;

    // -- Exec: a click on the top painted data row.
    let popup = rendered_popup(&driver).ok_or("should render the picker popup")?;
    let top_row = body_row_with(&driver, "openrouter/model-")?;
    let top_text = painted_row(&driver, top_row)?;
    click_cell(&mut driver, popup.x + 4, top_row).await?;

    // -- Check: the selection names the option that row printed.
    let selected = driver
        .state()
        .picker
        .active_state()
        .ok_or("should have an open picker")?
        .selected()
        .ok_or("should have a selected option")?;
    assert!(
        top_text.contains(selected.display.as_str()),
        "the clicked row prints the selected option {:?}; row: {top_text:?}",
        selected.display
    );
    assert_ne!(
        selected_index(&driver)?,
        29,
        "the click moved the selection off the scrolled tail"
    );
    Ok(())
}

/// WHILE the inline slash list is open, THEN a left click SHALL still be dropped
/// by the gesture gates and the composer's list SHALL keep its selection.
#[tokio::test]
async fn test_picker_click_is_dropped_while_the_inline_slash_popup_is_open() -> Result<()> {
    // -- Setup & Fixtures: the inline slash list over the composer.
    let mut driver = RenderLoopDriver::new(120, 30);
    driver
        .coordinator_mut()
        .state
        .check_inline_slash("/compact");
    assert_eq!(
        driver.state().picker.render_kind(),
        Some(PickerRenderKind::InlineSlash)
    );
    driver.advance_with_frame(&[]).await?;

    // -- Exec: a press over the composer.
    click_cell(&mut driver, 10, 26).await?;

    // -- Check: the list is still open on the same row.
    assert_eq!(
        driver.state().picker.render_kind(),
        Some(PickerRenderKind::InlineSlash)
    );
    assert_eq!(selected_index(&driver)?, 0);
    Ok(())
}

// endregion: --- Tests
