use super::*;

use crate::state::{
    InfoPanel, McpServerState, McpServerUsabilityState, PickerOption, PickerPayload,
};

/// Every modal popup sizes, clamps, and centers against the transcript pane, so
/// at a short terminal no popup reaches past the pane into the input and status
/// box below it.
#[tokio::test]
async fn test_modal_popups_stay_inside_transcript_pane_at_eight_rows() -> Result<()> {
    // -- Setup & Fixtures: one surface per iteration, the five pickers plus the
    // Mcps info panel.
    let surfaces = ["palette", "models", "agent", "sessions", "themes", "mcps"];

    for label in surfaces {
        // -- Setup & Fixtures: a fresh 8-row driver per surface.
        let mut driver = RenderLoopDriver::new(60, 8);
        open_surface(&mut driver.coordinator_mut().state, label);

        // -- Exec & Check: the rendered popup border must lie inside the pane.
        driver.advance_with_frame(&[]).await?;
        let (x, y, width, height) =
            rendered_popup_rect(&driver).ok_or("should render the popup border")?;
        let pane = driver.state().scroll.transcript_area;
        assert!(
            x >= pane.x
                && y >= pane.y
                && x + width <= pane.x + pane.width
                && y + height <= pane.y + pane.height,
            "{label}: popup ({x}, {y}, {width}, {height}) must stay inside the transcript pane \
             ({}, {}, {}, {}); buffer:\n{}",
            pane.x,
            pane.y,
            pane.width,
            pane.height,
            driver.buffer_text()
        );
    }
    Ok(())
}

// region:    --- Test Support

/// WHEN a picker's rows need fewer than its kind's cap, THEN the popup SHALL
/// shrink to those rows plus its frame, query row, and header, never below the
/// kind's minimum height.
#[tokio::test]
async fn test_modal_popup_height_is_measured_from_content() -> Result<()> {
    // -- Setup & Fixtures: two themes need 2 rows + frame 2 + query 1 + header
    // 1 = 6, under the themes 8-row minimum.
    let mut short = RenderLoopDriver::new(56, 20);
    short.coordinator_mut().state.set_picker_options(
        ActivePicker::Theme,
        ["Nord", "Dracula"].map(theme_option).to_vec(),
    );
    short
        .coordinator_mut()
        .state
        .picker
        .open(ActivePicker::Theme);

    // -- Setup & Fixtures: twelve themes need 16 rows, over the 12-row cap.
    let mut tall = RenderLoopDriver::new(56, 20);
    tall.coordinator_mut().state.set_picker_options(
        ActivePicker::Theme,
        (0..12)
            .map(|idx| theme_option(&format!("Theme {idx}")))
            .collect(),
    );
    tall.coordinator_mut()
        .state
        .picker
        .open(ActivePicker::Theme);

    // -- Exec
    short.advance_with_frame(&[]).await?;
    tall.advance_with_frame(&[]).await?;

    // -- Check
    let (_, _, short_width, short_height) =
        rendered_popup_rect(&short).ok_or("should render the short themes popup")?;
    let (_, _, tall_width, tall_height) =
        rendered_popup_rect(&tall).ok_or("should render the tall themes popup")?;
    assert_eq!(
        (short_width, short_height),
        (32, 8),
        "two theme rows must clamp the popup up to its 8-row minimum:\n{}",
        short.buffer_text()
    );
    assert_eq!(
        (tall_width, tall_height),
        (32, 12),
        "twelve theme rows must clamp the popup down to its 12-row cap:\n{}",
        tall.buffer_text()
    );
    Ok(())
}

/// WHEN a picker renders at a content-measured height, THEN every row it paints
/// SHALL stay inside the popup's inner area: no footer text lands on the border.
#[tokio::test]
async fn test_modal_popup_content_stays_inside_the_border() -> Result<()> {
    // -- Setup & Fixtures: two models and a footer, whose popup is measured to
    // 4 chrome rows + 2 rows + 2 footer rows = 8, under the 20-row cap.
    let mut driver = RenderLoopDriver::new(62, 24);
    driver.coordinator_mut().state.set_picker_options(
        ActivePicker::Model,
        (0..2)
            .map(|idx| agnt_runtime::protocol::picker::ModelPickerOption {
                provider: "openrouter".to_string(),
                model: format!("model-{idx}"),
                identity: format!("openrouter/model-{idx}"),
                display: format!("openrouter/model-{idx}"),
                active: idx == 0,
                context_window: None,
                max_output: None,
                configured: false,
                provider_display_name: String::new(),
                levels: Vec::new(),
                cost: None,
            })
            .collect(),
    );
    driver
        .coordinator_mut()
        .state
        .picker
        .open(ActivePicker::Model);

    // -- Exec
    driver.advance_with_frame(&[]).await?;

    // -- Check
    let popup = rendered_popup(&driver).ok_or("should render the models popup border")?;
    let popup_text = driver.buffer_text_in_rect(popup);
    let lines: Vec<&str> = popup_text.lines().collect();
    assert!(
        popup.height < 20,
        "two models must not reserve the 20-row cap: {popup:?}\n{popup_text}"
    );
    assert!(
        popup_text.contains("openrouter/model-0") && popup_text.contains("openrouter/model-1"),
        "both model rows must render inside the measured popup:\n{popup_text}"
    );
    let bottom = lines.last().ok_or("should render the popup border")?;
    assert!(
        bottom.chars().all(|ch| matches!(ch, '╰' | '─' | '╯' | ' ')),
        "the bottom border row must carry the frame alone: {bottom:?}\n{popup_text}"
    );
    assert!(
        lines.first().is_some_and(|top| top.contains("Models")),
        "the top border row carries the popup title:\n{popup_text}"
    );
    Ok(())
}

/// One theme picker option with `display` as its label.
fn theme_option(display: &str) -> PickerOption {
    PickerOption {
        id: display.to_string(),
        display: display.to_string(),
        search_text: display.to_string(),
        section: None,
        sort_key: Vec::new(),
        payload: PickerPayload::Theme,
    }
}

/// Opens one modal surface on the state: a picker for the picker labels, the
/// Mcps info panel with one failed server otherwise.
fn open_surface(state: &mut AppState, label: &str) {
    match label {
        "palette" => {
            state.picker.open(ActivePicker::CommandPalette);
        }
        "models" => {
            state.picker.open(ActivePicker::Model);
        }
        "agent" => {
            state.picker.open(ActivePicker::Agent);
        }
        "sessions" => {
            state.picker.open(ActivePicker::Session);
        }
        "themes" => {
            state.picker.open(ActivePicker::Theme);
        }
        _ => {
            state.status.mcp.set_mcp_servers(vec![McpServerState {
                name: "k8s".to_string(),
                state: McpServerUsabilityState::Failed,
            }]);
            state.status.mcp.set_mcp_server_state_by_name_with_reason(
                "k8s",
                McpServerUsabilityState::Failed,
                Some("connection refused".to_string()),
            );
            state.open_info_panel(InfoPanel::Mcps);
        }
    }
}

// endregion: --- Test Support
