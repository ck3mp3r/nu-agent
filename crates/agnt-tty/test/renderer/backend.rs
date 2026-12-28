//! TtyBackend tests: the planned block's rows, the boundary block's spacer, the
//! call-line identity rail, and wrap parity with the plain backend.

use agnt_render::catalog::{LaneKind, LaneLine};
use agnt_render::transcript::ir::MessageRole;
use agnt_render::transcript::manager::TranscriptManager;
use agnt_render::transcript::render::RowContext;
use agnt_render::{Gallery, LayoutPlanner, RowRect, Theme, TranscriptBackend};

use crate::renderer::backend::TtyBackend;

use super::support::{item, message_entry, plain_display, plain_rows, render, tool_entry};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// ---------------------------------------------------------------------------
// Frame accounting
// ---------------------------------------------------------------------------

/// A planned block's rows are exactly the rows the block carries: the encoder
/// writes them in order and places nothing itself.
#[test]
fn test_renderer_backend_paints_the_rows_it_is_handed() -> Result<()> {
    // -- Setup & Fixtures
    let width = Gallery::WIDTH;

    // -- Exec & Check
    for sample in Gallery::samples() {
        let block = item(&sample.entry, width, false, 0);
        let expected = block.rows.len();
        let mut painting = TtyBackend::new(true);
        painting.paint_item(&block, &Theme::default());
        assert_eq!(
            painting.output().len(),
            expected,
            "the painted rows are the block's rows for {}",
            sample.name
        );
        assert!(expected > 0, "{} renders at least one row", sample.name);
    }
    Ok(())
}

/// WHEN a boundary block is painted, THEN its one row SHALL be the bare gap the
/// rules emitted: the pane's own background, no rail and no surface — a
/// component's bled row is its own, and the manager places bare gaps only.
#[test]
fn test_renderer_backend_paints_a_boundary_block_as_its_spacer() -> Result<()> {
    // -- Setup & Fixtures
    let theme = Theme::default();
    let mut manager = TranscriptManager::default();
    manager.append(message_entry(MessageRole::Assistant, "the reply"));
    manager.append(message_entry(MessageRole::User, "hi"));
    let width = 20;
    let plan = LayoutPlanner::plan(&manager, &RowContext::new(width, false, 0));
    let rows: Vec<_> = plan
        .items
        .iter()
        .filter(|planned| planned.entry.is_none() && planned.index == 0)
        .flat_map(|planned| planned.rows.iter().cloned())
        .collect();

    // -- Exec
    let mut painting = TtyBackend::new(false);
    for (index, row) in rows.iter().enumerate() {
        let block = agnt_render::PlannedItem {
            index: 0,
            entry: None,
            rect: RowRect::new(index, width, 1),
            rows: vec![row.clone()],
        };
        painting.paint_item(&block, &theme);
    }

    // -- Check: the pair opens on the pane with one bare row.
    assert_eq!(
        painting.output().len(),
        1,
        "assistant -> user is one bare row"
    );
    assert_eq!(painting.output()[0], "", "the gap stands on the bare pane");
    Ok(())
}

// ---------------------------------------------------------------------------
// Call line
// ---------------------------------------------------------------------------

/// A call the drawer rails draws the identity alone on the ANSI call line, the
/// same text the plain backend draws: no surface appends the arguments summary
/// the rail replaces.
#[test]
fn test_renderer_backend_identity_rail_matches_the_plain_call_line() -> Result<()> {
    // -- Setup & Fixtures: a tool of no tailored kind — it has no call line of
    // its own — whose display takes the rail's place.
    let entry = tool_entry(
        "plugin_tool",
        r#"{"path":"a.rs"}"#,
        Some(plain_display("body")),
    );

    // -- Exec
    let tty = render(&entry, 40, false);
    let plain = plain_rows(&entry, 40);
    let call_line = tty
        .first()
        .ok_or("the entry renders")?
        .strip_prefix("  ⚙ ✓ ")
        .ok_or("the call row carries the tool decoration")?;

    // -- Check
    assert_eq!(call_line, "plugin_tool");
    assert_eq!(Some(call_line), plain.first().map(String::as_str));
    assert_eq!(tty.get(1), Some(&"    body".to_string()));
    Ok(())
}

/// A call with no display keeps the name and the call line it derived from its
/// own arguments, so the rail change leaves the unriled case untouched.
#[test]
fn test_renderer_backend_call_without_a_display_keeps_its_arguments() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool_entry("plugin_tool", r#"{"path":"a.rs"}"#, None);

    // -- Exec
    let rows = render(&entry, 40, false);

    // -- Check
    assert_eq!(rows, ["  ⚙ ✓ plugin_tool", "    → {\"path\":\"a.rs\"}"]);
    Ok(())
}

// ---------------------------------------------------------------------------
// Wrap parity
// ---------------------------------------------------------------------------

/// A content line wider than the rect breaks at the plain backend's points once
/// the lane's own columns are spent: the TTY's rows, their head stripped, are
/// the plain backend's rows at the lane's content budget.
#[test]
fn test_renderer_backend_wrap_parity_with_plain_backend() -> Result<()> {
    // -- Setup & Fixtures
    let entry = message_entry(MessageRole::User, "alpha beta gamma delta");
    let width = 12;

    // -- Exec
    let plain = plain_rows(&entry, width);
    let rows = render(&entry, width, false);
    let head = LaneLine::new(LaneKind::of_entry(&entry))
        .head(None, false)
        .text();
    let stripped: Vec<String> = rows
        .iter()
        .map(|row| {
            row.strip_prefix(head.as_str())
                .map(str::to_string)
                .ok_or_else(|| format!("row {row:?} must start with {head:?}").into())
        })
        .collect::<Result<Vec<String>>>()?;

    // -- Check
    assert_eq!(stripped, plain);
    assert_eq!(plain, ["", "alpha", "beta", "gamma", "delta", ""]);
    Ok(())
}

// ---------------------------------------------------------------------------
// Item seam parity
// ---------------------------------------------------------------------------

/// WHEN one entry is painted through the item seam, THEN the drawer SHALL write
/// the rows the landed path writes for the same entry: the plan carries the rows
/// the measure answers, so the two seams cannot drift.
#[test]
fn test_renderer_backend_paint_item_matches_the_landed_path() -> Result<()> {
    // -- Setup & Fixtures
    let width = Gallery::WIDTH;
    let theme = Theme::from(&agnt_render::ThemeName::CatppuccinMocha.resolve());

    // -- Exec & Check
    for sample in Gallery::samples() {
        let mut manager = TranscriptManager::default();
        manager.append(sample.entry.clone());
        let plan = LayoutPlanner::plan(&manager, &RowContext::new(width, false, 0));
        let planned_item = plan.items.first().ok_or("the entry is planned")?;

        let mut landed = TtyBackend::new(true);
        landed.paint_item(&item(&sample.entry, width, false, 0), &theme);

        let mut planned = TtyBackend::new(true);
        planned.paint_item(planned_item, &theme);

        assert_eq!(planned.output(), landed.output(), "{}", sample.name);
    }
    Ok(())
}
