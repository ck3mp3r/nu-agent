//! The reasoning (level) popup's render: its frame, its hint row, and the rows
//! Default plus the model's levels.

use super::*;

use crate::interaction::input::Key;
use crate::state::{ActivePicker, PickerRenderKind};

/// A model row for `openai/gpt-5.4` that lists `none` and `high`.
fn levelled_model() -> agnt_runtime::protocol::picker::ModelPickerOption {
    agnt_runtime::protocol::picker::ModelPickerOption {
        provider: "openai".to_string(),
        model: "gpt-5.4".to_string(),
        identity: "openai/gpt-5.4".to_string(),
        display: "openai / gpt-5.4".to_string(),
        active: false,
        context_window: None,
        max_output: None,
        configured: false,
        provider_display_name: String::new(),
        cost: None,
        levels: ["none", "high"]
            .iter()
            .map(|level| (*level).to_string())
            .collect(),
    }
}

/// WHEN the level popup is open, THE frame SHALL draw its title, the query
/// hint, and the rows Default plus the model's levels.
#[tokio::test]
async fn test_reasoning_popup_renders_default_and_the_listed_levels() -> Result<()> {
    // -- Setup & Fixtures: the model list open on the levelled row, confirmed.
    let mut driver = RenderLoopDriver::new(80, 24);
    let state = &mut driver.coordinator_mut().state;
    state.set_picker_options(ActivePicker::Model, vec![levelled_model()]);
    state.picker.open(ActivePicker::Model);
    state.picker.position_selection("openai/gpt-5.4");
    let _ = state
        .picker
        .handle_key(Key::Enter, &agnt_kernel::ActiveModel::new("openai/gpt-5.4"));
    assert_eq!(
        state.picker.render_kind(),
        Some(PickerRenderKind::ModelLevel),
        "the fixture must open the level popup"
    );

    // -- Exec
    driver.advance_with_frame(&[]).await?;

    // -- Check: the popup's frame and rows are painted.
    let popup = super::render::frame::modal_rect_for_panel(
        driver.state().scroll.transcript_area,
        super::render::frame::ModalPanelKind::ModelLevels,
        None,
    );
    let popup_text = driver.buffer_text_in_rect(popup);
    assert!(
        popup_text.contains("Reasoning"),
        "the popup frame carries its title: {popup_text:?}"
    );
    for row in ["Default", "none", "high"] {
        assert!(
            popup_text.contains(row),
            "the popup lists {row}: {popup_text:?}"
        );
    }
    Ok(())
}

/// WHEN the status identity carries a level, THE model list SHALL still mark
/// the active model's row: the list's rows are bare and the level is chosen in
/// the popup.
#[tokio::test]
async fn test_model_picker_marks_the_active_model_of_a_levelled_identity() -> Result<()> {
    // -- Setup & Fixtures
    let mut driver = RenderLoopDriver::new(80, 24);
    let state = &mut driver.coordinator_mut().state;
    state.status.identity.active_model = agnt_kernel::ActiveModel {
        model: "openai/gpt-5.4".to_string(),
        level: Some("high".to_string()),
    };
    state.set_picker_options(ActivePicker::Model, vec![levelled_model(), plain_model()]);
    state.picker.open(ActivePicker::Model);

    // -- Exec
    driver.advance_with_frame(&[]).await?;

    // -- Check: the active model's row carries the marker, the other does not.
    let popup = super::render::frame::modal_rect_for_panel(
        driver.state().scroll.transcript_area,
        super::render::frame::ModalPanelKind::Models,
        None,
    );
    let popup_text = driver.buffer_text_in_rect(popup);
    let marked: Vec<&str> = popup_text
        .lines()
        .filter(|line| line.contains('*'))
        .collect();
    assert_eq!(
        marked.len(),
        1,
        "exactly one model row is marked active: {popup_text:?}"
    );
    assert!(
        marked[0].contains("gpt-5.4"),
        "the marked row is the active model, not its neighbour: {marked:?}"
    );
    Ok(())
}

/// A plain model row for the active-marker fixture.
fn plain_model() -> agnt_runtime::protocol::picker::ModelPickerOption {
    agnt_runtime::protocol::picker::ModelPickerOption {
        provider: "openai".to_string(),
        model: "gpt-4".to_string(),
        identity: "openai/gpt-4".to_string(),
        display: "openai / gpt-4".to_string(),
        active: false,
        context_window: None,
        max_output: None,
        configured: false,
        provider_display_name: String::new(),
        cost: None,
        levels: Vec::new(),
    }
}
