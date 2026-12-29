use super::*;

use crate::state::{PickerOption, PickerPayload};
use agnt_render::ThemeName;
use agnt_runtime::protocol::contracts::SharedUiAction;

/// Every theme row carries its variant's canonical display label: the dispatch
/// fills the options from the production name match, and the table below pins
/// each of the fifteen arms.
#[tokio::test]
async fn theme_picker_dispatch_shows_every_variant_label() -> Result<()> {
    // -- Setup & Fixtures: the fifteen labels the production match renders.
    let expected = [
        (ThemeName::CatppuccinMocha, "Catppuccin Mocha"),
        (ThemeName::CatppuccinLatte, "Catppuccin Latte"),
        (ThemeName::CatppuccinFrappe, "Catppuccin Frappe"),
        (ThemeName::CatppuccinMacchiato, "Catppuccin Macchiato"),
        (ThemeName::Nord, "Nord"),
        (ThemeName::GruvboxDark, "Gruvbox Dark"),
        (ThemeName::GruvboxLight, "Gruvbox Light"),
        (ThemeName::SolarizedDark, "Solarized Dark"),
        (ThemeName::SolarizedLight, "Solarized Light"),
        (ThemeName::TokyoNight, "Tokyo Night"),
        (ThemeName::TokyoNightStorm, "Tokyo Night Storm"),
        (ThemeName::TokyoNightDay, "Tokyo Night Day"),
        (ThemeName::Dracula, "Dracula"),
        (ThemeName::OneDark, "One Dark"),
        (ThemeName::OneLight, "One Light"),
    ];
    let mut driver = RenderLoopDriver::new(56, 20);

    // -- Exec & Check: the popup caps at twelve rows (an eight-row body), so the
    // fifteen themes overflow the band: the dispatch scrolls the active row into
    // view and the surface paints its bar on the band's last column. The label
    // itself always comes from the production name match.
    for name in ThemeName::all() {
        let label = expected
            .iter()
            .find_map(|(variant, label)| (*variant == name).then_some(*label))
            .ok_or(format!("missing table row for {name:?}"))?;
        driver.coordinator_mut().set_theme(name);
        assert!(
            driver
                .coordinator_mut()
                .state
                .execute_shared_ui_action(SharedUiAction::Themes),
            "the theme action must open the picker for {name:?}"
        );
        driver.advance_with_frame(&[]).await?;

        let popup = super::render::frame::modal_rect_for_panel(
            driver.state().scroll.transcript_area,
            super::render::frame::ModalPanelKind::Themes,
            None,
        );
        let popup_text = driver.buffer_text_in_rect(popup);
        let row = popup_text
            .lines()
            .find(|line| line.contains('❯'))
            .ok_or(format!("should render the highlighted {name:?} row"))?;
        let shown = row
            .trim_start_matches(['│', ' ', '❯'])
            .trim_end_matches(['│', ' ', '┃', '║']);
        assert_eq!(
            shown, label,
            "the highlighted {name:?} row must carry its canonical label; popup:\n{popup_text}"
        );
    }
    Ok(())
}

/// A theme display name wider than the Theme column renders ellipsized inside
/// the popup at the minimum popup width.
#[tokio::test]
async fn theme_picker_ellipsizes_long_display_name_at_narrow_width() -> Result<()> {
    // -- Setup & Fixtures
    let display = "t".repeat(60);
    let mut driver = RenderLoopDriver::new(56, 20);
    driver
        .coordinator_mut()
        .state
        .set_picker_options(ActivePicker::Theme, vec![theme_option(&display)]);
    driver
        .coordinator_mut()
        .state
        .picker
        .open(ActivePicker::Theme);

    // -- Exec
    driver.advance_with_frame(&[]).await?;

    // -- Check: popup width 32 → content width 28 → table 28 → theme budget
    // 28 - 3 = 25.
    let popup = super::render::frame::modal_rect_for_panel(
        driver.state().scroll.transcript_area,
        super::render::frame::ModalPanelKind::Themes,
        None,
    );
    let popup_text = driver.buffer_text_in_rect(popup);
    let row = popup_text
        .lines()
        .find(|line| line.contains('❯'))
        .ok_or("should render the selected theme row")?;
    let clipped = format!("{}…", "t".repeat(24));
    assert!(
        row.contains(&clipped),
        "the theme row should carry the ellipsized display name {clipped:?}; row: {row:?}\n{popup_text}"
    );
    Ok(())
}

/// A theme display name exactly as wide as the Theme column budget renders
/// unellipsized: the table spends no width on a dead marker column.
#[tokio::test]
async fn theme_picker_renders_budget_width_display_name_unellipsized() -> Result<()> {
    // -- Setup & Fixtures
    let display = "t".repeat(25);
    let mut driver = RenderLoopDriver::new(56, 20);
    driver
        .coordinator_mut()
        .state
        .set_picker_options(ActivePicker::Theme, vec![theme_option(&display)]);
    driver
        .coordinator_mut()
        .state
        .picker
        .open(ActivePicker::Theme);

    // -- Exec
    driver.advance_with_frame(&[]).await?;

    // -- Check: popup width 32 → content width 28 → table 28 → theme budget
    // 28 - 3 = 25.
    let popup = super::render::frame::modal_rect_for_panel(
        driver.state().scroll.transcript_area,
        super::render::frame::ModalPanelKind::Themes,
        None,
    );
    let popup_text = driver.buffer_text_in_rect(popup);
    let row = popup_text
        .lines()
        .find(|line| line.contains('❯'))
        .ok_or("should render the selected theme row")?;
    assert!(
        row.contains(&display),
        "a budget-width display name must render in full; row: {row:?}\n{popup_text}"
    );
    assert!(
        !row.contains('…'),
        "a budget-width display name must not be ellipsized; row: {row:?}\n{popup_text}"
    );
    Ok(())
}

/// A theme display name that fits the Theme column renders unchanged.
#[tokio::test]
async fn theme_picker_keeps_fitting_display_name_at_narrow_width() -> Result<()> {
    // -- Setup & Fixtures
    let display = "Catppuccin Macchiato".to_string();
    let mut driver = RenderLoopDriver::new(56, 20);
    driver
        .coordinator_mut()
        .state
        .set_picker_options(ActivePicker::Theme, vec![theme_option(&display)]);
    driver
        .coordinator_mut()
        .state
        .picker
        .open(ActivePicker::Theme);

    // -- Exec
    driver.advance_with_frame(&[]).await?;

    // -- Check
    let popup = super::render::frame::modal_rect_for_panel(
        driver.state().scroll.transcript_area,
        super::render::frame::ModalPanelKind::Themes,
        None,
    );
    let popup_text = driver.buffer_text_in_rect(popup);
    let row = popup_text
        .lines()
        .find(|line| line.contains("Catppuccin Macchiato"))
        .ok_or("should render the theme row")?;
    assert!(
        !row.contains('…'),
        "a fitting display name must not be ellipsized; row: {row:?}\n{popup_text}"
    );
    Ok(())
}

/// The themes popup fits its content: four short single-column names and no
/// footer do not need the agents/sessions surface.
#[tokio::test]
async fn theme_picker_popup_is_right_sized_to_its_content() -> Result<()> {
    // -- Setup & Fixtures
    let names = [
        "Catppuccin Mocha",
        "Catppuccin Latte",
        "Catppuccin Frappe",
        "Catppuccin Macchiato",
    ];
    let mut driver = RenderLoopDriver::new(56, 20);
    driver.coordinator_mut().state.set_picker_options(
        ActivePicker::Theme,
        names.iter().map(|name| theme_option(name)).collect(),
    );
    driver
        .coordinator_mut()
        .state
        .picker
        .open(ActivePicker::Theme);

    // -- Exec
    driver.advance_with_frame(&[]).await?;

    // -- Check: the popup clamps to its own (28, 32, 8, 12) range, not the
    // agents/sessions (56, 90, 10, 20) range, and its height is measured from
    // the four option rows plus the frame, the query row, and the header (8).
    let (x, y, width, height) =
        rendered_popup_rect(&driver).ok_or("should render the themes popup border")?;
    assert_eq!(
        (width, height),
        (32, 8),
        "the themes popup must be right-sized to its content; rendered:\n{}",
        driver.buffer_text()
    );
    let popup_text = driver.buffer_text_in_rect(ratatui::layout::Rect::new(x, y, width, height));
    for name in names {
        assert!(
            popup_text.contains(name),
            "every theme row must be visible in the popup; missing {name:?} in:\n{popup_text}"
        );
    }
    Ok(())
}

// region:    --- Test Support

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

// endregion: --- Test Support
