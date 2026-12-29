//! Model picker structure tests: column headers, glyph columns, and the
//! section-header bar and title placement.

use super::support::*;
use super::*;

#[tokio::test]
async fn model_picker_renders_column_header_row() -> Result<()> {
    // -- Setup & Fixtures
    let mut driver = RenderLoopDriver::new(120, 30);
    driver.coordinator_mut().state.set_picker_options(
        ActivePicker::Model,
        vec![agnt_runtime::protocol::picker::ModelPickerOption {
            provider: "openai".to_string(),
            model: "gpt-4o".to_string(),
            identity: "openai/gpt-4o".to_string(),
            display: "openai/gpt-4o".to_string(),
            active: true,
            context_window: Some(200000),
            max_output: None,
            configured: true,
            provider_display_name: String::new(),
            levels: Vec::new(),
            cost: Some(price_per_mtok(3.0, 15.0)),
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
    let area = driver.state().scroll.transcript_area;
    let popup = super::render::frame::modal_rect_for_panel(
        area,
        super::render::frame::ModalPanelKind::Models,
        None,
    );
    let popup_text = driver.buffer_text_in_rect(popup);
    let lines: Vec<&str> = popup_text.lines().collect();
    let header_row = lines
        .iter()
        .position(|l| l.contains("PRICE"))
        .ok_or("should find the column header row")?;
    let data_row = lines
        .iter()
        .position(|l| l.contains("openai/gpt-4o"))
        .ok_or("should find the model data row")?;
    assert!(
        lines[header_row].contains("MODEL"),
        "header row must render the MODEL label; row: {:?}\n{popup_text}",
        lines[header_row]
    );
    assert!(
        lines[header_row].contains("CTX"),
        "header row must render the CTX label; row: {:?}\n{popup_text}",
        lines[header_row]
    );
    assert!(
        header_row < data_row,
        "header row must sit above the data row; header: {header_row}, data: {data_row}\n{popup_text}"
    );
    Ok(())
}

#[tokio::test]
async fn model_picker_renders_glyph_columns_at_row_end() -> Result<()> {
    // -- Setup & Fixtures
    let mut driver = RenderLoopDriver::new(120, 30);
    let state = &mut driver.coordinator_mut().state;
    state.status.identity.active_model = agnt_kernel::ActiveModel::new("openai/gpt-4o");
    state.set_picker_options(
        ActivePicker::Model,
        vec![
            agnt_runtime::protocol::picker::ModelPickerOption {
                provider: "openai".to_string(),
                model: "gpt-4o".to_string(),
                identity: "openai/gpt-4o".to_string(),
                display: "openai/gpt-4o".to_string(),
                active: true,
                context_window: Some(200000),
                max_output: None,
                configured: true,
                provider_display_name: "OpenAI".to_string(),
                levels: Vec::new(),
                cost: Some(price_per_mtok(3.0, 15.0)),
            },
            agnt_runtime::protocol::picker::ModelPickerOption {
                provider: "anthropic".to_string(),
                model: "claude-3-5-sonnet".to_string(),
                identity: "anthropic/claude-3-5-sonnet".to_string(),
                display: "anthropic/claude-3-5-sonnet".to_string(),
                active: false,
                context_window: None,
                max_output: None,
                configured: false,
                provider_display_name: "Anthropic".to_string(),
                levels: Vec::new(),
                cost: None,
            },
        ],
    );
    driver
        .coordinator_mut()
        .state
        .picker
        .open(ActivePicker::Model);

    // -- Exec
    driver.advance_with_frame(&[]).await?;

    // -- Check
    let area = driver.state().scroll.transcript_area;
    let popup = super::render::frame::modal_rect_for_panel(
        area,
        super::render::frame::ModalPanelKind::Models,
        None,
    );
    let popup_text = driver.buffer_text_in_rect(popup);
    let lines: Vec<&str> = popup_text.lines().collect();
    let data_row = lines
        .iter()
        .position(|l| l.contains("openai/gpt-4o"))
        .ok_or("should find the model data row")?;
    let data_line = lines[data_row];
    let identity_at = data_line
        .find("openai/gpt-4o")
        .ok_or("data row should contain the identity")?;
    let active_at = data_line
        .find('*')
        .ok_or("data row should contain the active marker")?;
    let configured_at = data_line
        .find('◆')
        .ok_or("data row should contain the configured glyph")?;
    assert!(
        identity_at < active_at,
        "active marker must follow the identity; row: {data_line:?}\n{popup_text}"
    );
    assert!(
        identity_at < configured_at,
        "configured glyph must follow the identity; row: {data_line:?}\n{popup_text}"
    );
    assert!(
        data_line.ends_with("◆ │"),
        "selected+configured data line must end with the configured glyph; row: {data_line:?}\n{popup_text}"
    );
    let openai_group_row = lines
        .iter()
        .position(|l| l.contains("OpenAI"))
        .ok_or("should find the OpenAI provider group row")?;
    let anthropic_group_row = lines
        .iter()
        .position(|l| l.contains("Anthropic"))
        .ok_or("should find the Anthropic provider group row")?;
    assert!(
        lines[openai_group_row].contains("OpenAI"),
        "OpenAI group row must render the full provider name; row: {:?}\n{popup_text}",
        lines[openai_group_row]
    );
    assert!(
        lines[anthropic_group_row].contains("Anthropic"),
        "Anthropic group row must render the full provider name; row: {:?}\n{popup_text}",
        lines[anthropic_group_row]
    );
    Ok(())
}

#[tokio::test]
async fn model_picker_paints_section_header_without_a_background_band() -> Result<()> {
    // -- Setup & Fixtures
    let mut driver = RenderLoopDriver::new(120, 30);
    driver.coordinator_mut().state.set_picker_options(
        ActivePicker::Model,
        vec![
            model_option("ollama", "llama3", "Ollama"),
            model_option("ollama", "qwen2", "Ollama"),
            model_option("openai", "gpt-4o", "OpenAI"),
            model_option("openai", "gpt-4o-mini", "OpenAI"),
        ],
    );
    driver
        .coordinator_mut()
        .state
        .picker
        .open(ActivePicker::Model);

    // -- Exec
    driver.advance_with_frame(&[]).await?;

    // -- Check
    let area = driver.state().scroll.transcript_area;
    let popup = super::render::frame::modal_rect_for_panel(
        area,
        super::render::frame::ModalPanelKind::Models,
        None,
    );
    let popup_text = driver.buffer_text_in_rect(popup);
    let lines: Vec<&str> = popup_text.lines().collect();
    let palette = agnt_render::ThemeName::CatppuccinMocha.resolve();
    let theme = crate::rendering::theme::TuiTheme::default();
    let inner_x = popup.x + 1..=popup.x + popup.width - 2;

    for name in ["Ollama", "OpenAI"] {
        let row = lines
            .iter()
            .position(|line| line.contains(name))
            .ok_or(format!("should find the {name} section header row"))?;
        let y = popup.y + u16::try_from(row)?;
        for x in inner_x.clone() {
            assert_eq!(
                driver.cell_style_at(x, y).bg,
                Some(theme.base),
                "{name} header must not paint a band at x={x} on row {row}\n{popup_text}"
            );
        }
        let name_at = lines[row]
            .find(name)
            .ok_or(format!("{name} header row should contain the display name"))?;
        let name_col = lines[row][..name_at].chars().count();
        let name_x = popup.x + u16::try_from(name_col)?;
        let name_style = driver.cell_style_at(name_x, y);
        assert_eq!(
            name_style.fg,
            Some(crate::test_support::terminal_color(palette.subtle)),
            "{name} header text must render in subtext0\n{popup_text}"
        );
        assert!(
            name_style
                .add_modifier
                .contains(ratatui::style::Modifier::BOLD),
            "{name} header text must render bold\n{popup_text}"
        );
    }

    let plain_rows = [
        (
            "query",
            lines
                .iter()
                .position(|line| line.contains("Query:"))
                .ok_or("should find the query row")?,
        ),
        (
            "column header",
            lines
                .iter()
                .position(|line| line.contains("PRICE"))
                .ok_or("should find the column header row")?,
        ),
        (
            "model",
            lines
                .iter()
                .position(|line| line.contains("ollama/llama3"))
                .ok_or("should find a model row")?,
        ),
    ];
    for (label, row) in plain_rows {
        let y = popup.y + u16::try_from(row)?;
        for x in inner_x.clone() {
            assert_eq!(
                driver.cell_style_at(x, y).bg,
                Some(theme.base),
                "{label} row must keep the base background at x={x} on row {row}\n{popup_text}"
            );
        }
    }
    Ok(())
}

#[tokio::test]
async fn model_picker_flushes_section_titles_left_of_the_indented_rows() -> Result<()> {
    // -- Setup & Fixtures
    let mut driver = RenderLoopDriver::new(120, 30);
    driver.coordinator_mut().state.set_picker_options(
        ActivePicker::Model,
        vec![
            model_option("ollama", "llama3", "Ollama"),
            model_option("openai", "gpt-4o", "OpenAI"),
        ],
    );
    driver
        .coordinator_mut()
        .state
        .picker
        .open(ActivePicker::Model);

    // -- Exec
    driver.advance_with_frame(&[]).await?;

    // -- Check
    let area = driver.state().scroll.transcript_area;
    let popup = super::render::frame::modal_rect_for_panel(
        area,
        super::render::frame::ModalPanelKind::Models,
        None,
    );
    let popup_text = driver.buffer_text_in_rect(popup);
    let lines: Vec<&str> = popup_text.lines().collect();

    for name in ["Ollama", "OpenAI"] {
        let row = lines
            .iter()
            .position(|line| line.contains(name))
            .ok_or(format!("should find the {name} section header row"))?;
        let y = popup.y + u16::try_from(row)?;
        let name_at = lines[row]
            .find(name)
            .ok_or(format!("{name} header row should contain the display name"))?;
        let name_col = lines[row][..name_at].chars().count();
        let name_x = popup.x + u16::try_from(name_col)?;
        assert_eq!(
            name_x,
            popup.x + 4,
            "{name} title must start flush-left in the MODEL column\n{popup_text}"
        );
        assert!(
            !lines[row].contains('◆'),
            "{name} title must carry no configured glyph; row: {:?}\n{popup_text}",
            lines[row]
        );
        assert!(
            driver
                .cell_style_at(name_x, y)
                .add_modifier
                .contains(ratatui::style::Modifier::BOLD),
            "{name} title must render bold\n{popup_text}"
        );
    }

    let model_row = lines
        .iter()
        .position(|line| line.contains("ollama/llama3"))
        .ok_or("should find a model row")?;
    let identity_at = lines[model_row]
        .find("ollama/llama3")
        .ok_or("model row should contain the identity")?;
    let identity_col = lines[model_row][..identity_at].chars().count();
    let identity_x = popup.x + u16::try_from(identity_col)?;
    assert_eq!(
        identity_x,
        popup.x + 6,
        "model identity must keep its two-space indent\n{popup_text}"
    );
    Ok(())
}

/// The heads derive from the FILTERED options, so a provider whose every model
/// the query filtered out loses its head with them.
#[tokio::test]
async fn model_picker_drops_the_head_of_a_filtered_out_provider() -> Result<()> {
    // -- Setup & Fixtures
    let mut driver = RenderLoopDriver::new(120, 30);
    driver.coordinator_mut().state.set_picker_options(
        ActivePicker::Model,
        vec![
            model_option("ollama", "llama3", "Ollama"),
            model_option("openai", "gpt-4o", "OpenAI"),
        ],
    );
    let state = &mut driver.coordinator_mut().state;
    state.picker.open(ActivePicker::Model);
    state
        .picker
        .active_state_mut()
        .ok_or("should have an active model picker")?
        .append_query_char('l');

    // -- Exec
    driver.advance_with_frame(&[]).await?;

    // -- Check
    let area = driver.state().scroll.transcript_area;
    let popup = super::render::frame::modal_rect_for_panel(
        area,
        super::render::frame::ModalPanelKind::Models,
        None,
    );
    let popup_text = driver.buffer_text_in_rect(popup);
    let lines: Vec<&str> = popup_text.lines().collect();
    let head_row = lines
        .iter()
        .position(|line| line.contains("Ollama"))
        .ok_or("should keep the surviving provider head")?;
    assert!(
        !popup_text.contains("OpenAI"),
        "the filtered-out provider must lose its head\n{popup_text}"
    );
    assert!(
        lines[head_row].contains("Ollama") && !lines[head_row].contains('◆'),
        "the surviving head must carry no configured glyph; row: {:?}\n{popup_text}",
        lines[head_row]
    );
    Ok(())
}
