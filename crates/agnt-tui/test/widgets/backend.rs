//! Backend seam tests: absolute rows, clearing, and plan parity.

use super::support::*;
use crate::widgets::RatatuiBackend;
use agnt_render::transcript::ir::MessageRole;
use agnt_render::transcript::manager::TranscriptManager;
use agnt_render::transcript::render::RowContext;
use agnt_render::{Gallery, LayoutPlanner, TranscriptBackend};

/// WHEN the backend renders an entry at a non-zero row, THE entry SHALL land on
/// that absolute frame row.
#[test]
fn test_widgets_backend_renders_at_the_absolute_rect_row() -> Result<()> {
    // -- Setup & Fixtures
    let entry = message_entry(MessageRole::User, "Hello there");

    // -- Exec
    let (backend, _rows) = render_at(&entry, 3)?;

    // -- Check
    for y in 0..3u16 {
        assert!(
            row_text(&backend, y).trim().is_empty(),
            "row {y} stays blank above the entry"
        );
    }
    assert_eq!(
        row_text(&backend, 3).trim_end(),
        "╎",
        "the entry's own top margin lands on the rect's first row"
    );
    assert!(row_text(&backend, 4).contains("Hello there"));
    Ok(())
}

/// WHEN the backend is cleared, THE painted surface SHALL be blank again.
#[test]
fn test_widgets_backend_clear_blanks_the_surface() -> Result<()> {
    // -- Setup & Fixtures
    let entry = message_entry(MessageRole::User, "Hello there");

    // -- Exec
    let (mut backend, _rows) = render_at(&entry, 0)?;
    backend.clear();

    // -- Check
    for y in 0..HEIGHT {
        assert!(
            row_text(&backend, y).trim().is_empty(),
            "row {y} is blank after clear"
        );
    }
    Ok(())
}

/// WHEN the planner plans the gallery samples and the backend paints them, THE
/// painted rows SHALL land exactly where the plan puts them.
#[test]
fn test_widgets_backend_paints_the_planned_rects() -> Result<()> {
    // -- Setup & Fixtures
    let entries: Vec<_> = Gallery::samples()
        .into_iter()
        .map(|sample| sample.entry)
        .collect();
    let width = usize::from(WIDTH);
    let mut manager = TranscriptManager::default();
    for entry in &entries {
        manager.append(entry.clone());
    }
    let plan = LayoutPlanner::plan(&manager, &RowContext::new(width, false, 0));
    // The frame spans the plan exactly: the gallery's row count is not a
    // fixture constant, so a new sample must not overflow the paint area.
    let planned_rows = plan
        .items
        .iter()
        .map(|item| item.rect.row + item.rect.rows)
        .max()
        .unwrap_or(1);
    let mut planned = RatatuiBackend::new(WIDTH, u16::try_from(planned_rows.max(1))?);

    // -- Exec: paint every entry at its planned rect.
    for item in plan.items.iter().filter(|item| item.entry.is_some()) {
        planned.paint_item(item, &test_theme());
    }

    // -- Check: each entry's cells match a fresh render at row 0.
    for entry_plan in plan.items.iter().filter(|item| item.entry.is_some()) {
        let entry = entries
            .get(entry_plan.index)
            .ok_or("planned index must exist")?;
        // The fresh frame is sized to the entry's rect, not the fixture height:
        // the gallery's row counts are not fixture constants, so a new sample
        // must not overrun the surface.
        let alone_rows = u16::try_from(entry_plan.rect.rows)?;
        let mut alone = RatatuiBackend::new(WIDTH, alone_rows.max(1));
        alone.paint_item(
            &crate::test_support::entry_item(entry, width),
            &test_theme(),
        );
        for offset in 0..entry_plan.rect.rows {
            let planned_y = u16::try_from(entry_plan.rect.row + offset)?;
            let alone_y = u16::try_from(offset)?;
            for x in 0..WIDTH {
                assert_eq!(
                    planned.buffer()[(x, planned_y)].symbol(),
                    alone.buffer()[(x, alone_y)].symbol(),
                    "symbol at ({x}, {planned_y})"
                );
                assert_eq!(
                    planned.buffer()[(x, planned_y)].style(),
                    alone.buffer()[(x, alone_y)].style(),
                    "style at ({x}, {planned_y})"
                );
            }
        }
    }
    Ok(())
}

/// WHEN one entry is painted through the item seam, THEN the item SHALL paint
/// the cells the landed path paints for the same entry: the plan carries the rows
/// the measure answers, so the two seams cannot drift.
#[test]
fn test_widgets_backend_paint_item_matches_the_landed_path() -> Result<()> {
    // -- Setup & Fixtures
    let width = usize::from(WIDTH);
    let theme = test_theme();

    // -- Exec & Check
    for sample in Gallery::samples() {
        let mut manager = TranscriptManager::default();
        manager.append(sample.entry.clone());
        let plan = LayoutPlanner::plan(&manager, &RowContext::new(width, false, 0));
        let item = plan.items.first().ok_or("the entry is planned")?;

        let (landed, _rows) = render_at(&sample.entry, 0)?;
        let mut planned = blank_backend();
        planned.paint_item(item, &theme);

        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                assert_eq!(
                    planned.buffer()[(x, y)].symbol(),
                    landed.buffer()[(x, y)].symbol(),
                    "{} symbol at ({x}, {y})",
                    sample.name
                );
                assert_eq!(
                    planned.buffer()[(x, y)].style(),
                    landed.buffer()[(x, y)].style(),
                    "{} style at ({x}, {y})",
                    sample.name
                );
            }
        }
    }
    Ok(())
}
