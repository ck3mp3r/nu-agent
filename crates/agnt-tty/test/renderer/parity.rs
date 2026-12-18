//! The parity property (design §4.2) for the TTY backend: the plan's row
//! accounting equals the painted row count over the gallery corpus, and every
//! boundary block the rules place is a blank row save where it bleeds a user turn.

use agnt_render::transcript::manager::TranscriptManager;
use agnt_render::transcript::render::RowContext;
use agnt_render::{Gallery, LayoutPlanner, Theme};

use crate::renderer::backend::TtyBackend;

/// Plan the gallery corpus, paint it through the plan, and compare the
/// accounting.
#[test]
fn test_parity_tty_plan_rows_equal_painted_rows() -> Result<()> {
    // -- Setup & Fixtures
    let width = Gallery::WIDTH;
    let mut manager = TranscriptManager::default();
    for sample in Gallery::samples() {
        manager.append(sample.entry);
    }

    // -- Exec
    let plan = LayoutPlanner::plan(&manager, &RowContext::new(width, false, 0));
    let mut painting = TtyBackend::new(false);
    plan.paint(&mut painting, &Theme::default());

    // -- Check
    assert_eq!(
        painting.into_rows().len(),
        plan.total_rows,
        "painted rows must equal the planned total"
    );
    for item in plan.items.iter().filter(|item| item.entry.is_some()) {
        assert_eq!(
            item.rect.rows,
            item.rows.len(),
            "an entry's rect is the row stream it carries"
        );
    }
    assert_eq!(
        plan.items.iter().map(|item| item.rect.rows).sum::<usize>(),
        plan.total_rows,
        "the frame totals the blocks it places"
    );
    Ok(())
}

/// WHEN a boundary block is painted, THEN its row SHALL be blank save where the
/// rules bleed a user turn: there the row is the block's rail and nothing else.
#[test]
fn test_parity_tty_boundary_rows_carry_only_their_bleed() -> Result<()> {
    // -- Setup & Fixtures
    let width = Gallery::WIDTH;
    let mut manager = TranscriptManager::default();
    for sample in Gallery::samples() {
        manager.append(sample.entry);
    }

    // -- Exec
    let plan = LayoutPlanner::plan(&manager, &RowContext::new(width, false, 0));
    let mut painting = TtyBackend::new(false);
    plan.paint(&mut painting, &Theme::default());
    let rows = painting.into_rows();

    // -- Check
    let mut boundaries = 0;
    for item in plan.items.iter().filter(|item| item.entry.is_none()) {
        boundaries += 1;
        let bleeds = item.rows.iter().any(|row| row.line.surface.is_some());
        let expected = if bleeds { "╎ " } else { "" };
        let line = rows
            .get(item.rect.row)
            .ok_or("the boundary row is written")?;
        assert_eq!(
            line, expected,
            "boundary row {} carries the block's rail and nothing else",
            item.rect.row
        );
    }
    assert!(boundaries > 0, "the corpus owes at least one spacer");
    Ok(())
}

// ---------------------------------------------------------------------------
// Test Support
// ---------------------------------------------------------------------------

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;
