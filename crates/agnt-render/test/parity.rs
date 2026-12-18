//! The parity property (design §4.2): the plan's row accounting equals what the
//! backend paints over the gallery corpus, and every boundary block the rules
//! place is a blank row.

use crate::gallery::Gallery;
use crate::plain::PlainBackend;
use crate::planner::LayoutPlanner;
use crate::theme::Theme;
use crate::transcript::manager::TranscriptManager;
use crate::transcript::render::RowContext;

/// WHEN the gallery's entries are planned and painted, THEN the painted row count
/// SHALL equal the plan's total, and every entry block SHALL carry exactly the rows
/// its rect spans.
#[test]
fn test_parity_plan_rows_equal_painted_rows() -> Result<()> {
    // -- Setup & Fixtures
    let width = Gallery::WIDTH;
    let mut manager = TranscriptManager::default();
    for sample in Gallery::samples() {
        manager.append(sample.entry);
    }

    // -- Exec
    let plan = LayoutPlanner::plan(&manager, &RowContext::new(width, false, 0));
    let mut painting = PlainBackend::default();
    plan.paint(&mut painting, &Theme::default());

    // -- Check: the rows the plan carries are the rows it painted.
    assert_eq!(
        painting.line_count(),
        plan.total_rows,
        "painted rows must equal the planned total"
    );
    assert_eq!(
        plan.items.iter().map(|item| item.rect.rows).sum::<usize>(),
        plan.total_rows,
        "the frame totals the rects it places"
    );
    for item in plan.items.iter().filter(|item| item.entry.is_some()) {
        assert_eq!(
            item.rect.rows,
            item.rows.len(),
            "an entry's rect is the row stream it carries"
        );
        assert!(item.rect.rows > 0, "an entry renders at least one row");
    }
    Ok(())
}

/// WHEN the plan places a boundary block, THEN its row SHALL stay blank: no row is
/// silently dropped and no spacer carries content.
#[test]
fn test_parity_boundary_rows_paint_blank() -> Result<()> {
    // -- Setup & Fixtures
    let width = Gallery::WIDTH;
    let mut manager = TranscriptManager::default();
    for sample in Gallery::samples() {
        manager.append(sample.entry);
    }

    // -- Exec
    let plan = LayoutPlanner::plan(&manager, &RowContext::new(width, false, 0));
    let mut painting = PlainBackend::default();
    plan.paint(&mut painting, &Theme::default());

    // -- Check
    let mut boundaries = 0;
    for item in plan.items.iter().filter(|item| item.entry.is_none()) {
        boundaries += 1;
        let line = painting
            .output()
            .get(item.rect.row)
            .ok_or("a spacer row is written")?;
        assert!(
            line.is_empty(),
            "spacer row {} must stay blank, got {line:?}",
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
