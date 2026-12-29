use super::*;

use crate::rendering::theme::TuiTheme;
use crate::state::DiscoverableSkill;

/// One skill row with a description.
fn skill(name: &str, source: &str, description: Option<&str>) -> DiscoverableSkill {
    DiscoverableSkill {
        source_priority: 0,
        source: source.to_string(),
        name: name.to_string(),
        description: description.map(str::to_string),
    }
}

/// The style the item row's span carrying `text` wears.
fn ink_of(row: &ratatui::text::Line<'_>, text: &str) -> Option<ratatui::style::Style> {
    row.spans
        .iter()
        .find(|span| span.content.as_ref() == text)
        .map(|span| span.style)
}

/// WHEN a skill row renders, THEN ITS name SHALL wear the emphasis ink, its
/// source tag the meta ink, and its description the tool-meta ink — three
/// distinct treatments on one row.
#[test]
fn test_skills_shape_item_row_carries_three_inks() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();
    let row = skill("alpha", "repo", Some("Alpha agent"));

    // -- Exec
    let line = TuiView::list_row(&row, &theme).ok_or("should draw the skill row")?;

    // -- Check: the row reads as one item, its parts in three distinct inks.
    assert_eq!(line.to_string(), "- alpha (repo) — Alpha agent");
    let name_ink = ink_of(&line, "alpha").ok_or("should style the name span")?;
    let tag_ink = ink_of(&line, "(repo)").ok_or("should style the source tag span")?;
    let desc_ink = ink_of(&line, "Alpha agent").ok_or("should style the description span")?;
    assert_eq!(
        name_ink, theme.picker_section_header,
        "the name must wear the emphasis ink"
    );
    assert_eq!(
        tag_ink, theme.subtle_meta,
        "the source tag must wear the meta ink"
    );
    assert_eq!(
        desc_ink, theme.tool_meta,
        "the description must wear the tool-meta ink"
    );
    assert_ne!(name_ink, tag_ink, "the name must read apart from the tag");
    assert_ne!(
        tag_ink, desc_ink,
        "the tag must read apart from the description"
    );
    Ok(())
}

/// WHEN a skill carries no description, THEN ITS row SHALL draw the name and
/// the source tag alone, with no separator.
#[test]
fn test_skills_shape_item_row_without_description() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();
    let row = skill("beta", "repo", None);

    // -- Exec
    let line = TuiView::list_row(&row, &theme).ok_or("should draw the skill row")?;

    // -- Check
    assert_eq!(line.to_string(), "- beta (repo)");
    assert_eq!(
        ink_of(&line, "beta"),
        Some(theme.picker_section_header),
        "the name keeps its emphasis ink"
    );
    Ok(())
}

/// WHEN the panel lists more than one skill, THEN a blank row SHALL separate
/// every pair of consecutive items, and no blank row SHALL sit before the first
/// item or after the last.
#[test]
fn test_skills_shape_panel_separates_items_with_blank_rows() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();
    let mut state = AppState::default();
    state.status.mcp.set_discoverable_skills(vec![
        skill("alpha", "repo", Some("Alpha agent")),
        skill("beta", "repo", None),
        skill("gamma", "home", Some("Gamma skill")),
    ]);

    // -- Exec
    let (_title, lines) = state.status.mcp.skills_panel_lines(80, &theme);
    let rows: Vec<String> = lines.iter().map(|line| line.to_string()).collect();

    // -- Check: head, item, blank, item, blank, item.
    assert_eq!(rows.len(), 6, "rows: {rows:?}");
    assert!(
        rows[1].starts_with("- alpha"),
        "the first item follows the head with no blank between: {rows:?}"
    );
    assert!(
        rows[2].trim().is_empty(),
        "one blank between items: {rows:?}"
    );
    assert!(
        rows[3].starts_with("- beta"),
        "the second item follows its separator: {rows:?}"
    );
    assert!(
        rows[4].trim().is_empty(),
        "one blank between items: {rows:?}"
    );
    assert!(
        rows[5].starts_with("- gamma"),
        "the last item closes the list: {rows:?}"
    );
    assert!(
        !rows[5].trim().is_empty(),
        "no blank row follows the last item: {rows:?}"
    );
    Ok(())
}

/// WHEN the Skills panel paints, THEN ONE item's name, source tag and
/// description SHALL land on the painted cells in their three inks.
#[tokio::test]
async fn test_skills_shape_rendered_item_carries_the_three_inks() -> Result<()> {
    // -- Setup & Fixtures
    let mut driver = RenderLoopDriver::new(100, 30);
    {
        let state = &mut driver.coordinator_mut().state;
        state
            .status
            .mcp
            .set_discoverable_skills(vec![skill("alpha", "repo", Some("Alpha agent"))]);
        state.open_info_panel(InfoPanel::Skills);
    }

    // -- Exec
    driver.advance_with_frame(&[]).await?;

    // -- Check: the painted item row wears a different ink on each part.
    let text = driver.buffer_text();
    let painted = text
        .lines()
        .find(|line| line.contains("- alpha (repo)"))
        .ok_or("should paint the skill item row")?;
    let row = u16::try_from(
        text.lines()
            .position(|line| line.contains("- alpha (repo)"))
            .ok_or("should paint the skill item row")?,
    )?;
    let column_of = |needle: &str| -> Result<u16> {
        let byte = painted
            .find(needle)
            .ok_or_else(|| format!("the painted row should carry {needle:?}"))?;
        Ok(u16::try_from(painted[..byte].chars().count())?)
    };
    let name = driver.cell_style_at(column_of("alpha")?, row);
    let tag = driver.cell_style_at(column_of("(repo)")?, row);
    let description = driver.cell_style_at(column_of("Alpha agent")?, row);
    let theme = &driver.state().theme;
    assert_eq!(
        (name.fg, name.add_modifier),
        (
            theme.picker_section_header.fg,
            theme.picker_section_header.add_modifier
        ),
        "the name must paint the emphasis ink"
    );
    assert_eq!(
        (tag.fg, tag.add_modifier),
        (theme.subtle_meta.fg, theme.subtle_meta.add_modifier),
        "the source tag must paint the meta ink"
    );
    assert_eq!(
        (description.fg, description.add_modifier),
        (theme.tool_meta.fg, theme.tool_meta.add_modifier),
        "the description must paint the tool-meta ink"
    );
    assert_ne!(name.fg, tag.fg, "the name paints apart from the tag");
    assert_ne!(
        tag.add_modifier, description.add_modifier,
        "the tag paints apart from the description"
    );
    Ok(())
}

/// WHEN an item's row wraps past the panel width, THEN the continuation rows
/// SHALL carry the source spans' inks.
#[test]
fn test_skills_shape_wrapped_item_keeps_the_span_inks() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();
    let mut state = AppState::default();
    state.status.mcp.set_discoverable_skills(vec![skill(
        "alpha",
        "repo",
        Some("Alpha agent that describes a great deal of work"),
    )]);

    // -- Exec
    let (_title, lines) = state.status.mcp.skills_panel_lines(30, &theme);

    // -- Check: every row below the first is a wrapped continuation of the
    // description and keeps its ink.
    let rows: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
    assert!(rows.len() > 2, "the item must wrap; rows: {rows:?}");
    for line in &lines[2..] {
        assert!(
            line.spans.iter().all(|span| span.style == theme.tool_meta),
            "a wrapped row must keep the description ink: {:?}",
            line.spans
        );
    }
    Ok(())
}
