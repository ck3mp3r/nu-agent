//! The master margin golden: the complete transcript geometry table, pinned once.
//!
//! The session is `user1 → reasoning → tool(banded) → tool(unbanded) → assistant →
//! user2`, so one frame holds every pair the planner's table names and every margin
//! a block owns: the user block's own bled margins and its footer pair, the rail's
//! single row, the card's own closing band row with the manager's one bare row after
//! it, and the reply's one row. The manager places bare gaps only, so the last user
//! block closes the frame on its own bottom margin.
//!
//! Every claim is pinned by position — a missing or extra row moves every block
//! under it — and at both widths, so the narrow frame's wrap budgets cannot hide a
//! row the wide one carries.

use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::render::{FamilyRender, RowContext};
use agnt_render::{Theme, ThemeName};

use super::margins_support::*;
use super::support::*;

// region:    --- Pair gaps

/// WHEN the master session is planned, THEN every gap SHALL be the shared pair
/// table's: user→reasoning 1, reasoning→card 1, card→tool 1, tool→assistant 1,
/// assistant→user 1 — the block's own margins stand on the user sides.
#[test]
fn test_margins_session_gaps_are_the_planner_table() -> Result<()> {
    // -- Exec
    let plan = plan(&session(), NARROW);

    // -- Check
    let gaps: Vec<usize> = plan
        .items
        .iter()
        .filter(|item| item.entry.is_some())
        .map(|item| gap_above(&plan, item.index).1)
        .collect();
    assert_eq!(
        gaps,
        [0, 1, 1, 1, 1, 1],
        "the pair gaps of the master session"
    );
    Ok(())
}

/// WHEN every pair paints, THEN the rows between two neighbouring blocks SHALL be
/// exactly the planned blanks — one where a rail or a card meets its neighbour — and
/// every one of them SHALL be bare: a bled row is a row the block owns.
#[test]
fn test_margins_session_pairs_paint_the_planned_blanks() -> Result<()> {
    // -- Setup & Fixtures
    let records = session();

    // -- Exec & Check
    for width in [NARROW, WIDE] {
        let plan = plan(&records, width);
        let rows = frame(&records, width, false, &Theme::default());
        for planned in plan.items.iter().filter(|item| item.entry.is_some()) {
            let (start, gap) = gap_above(&plan, planned.index);
            let blanks = &rows[start..start + gap];
            assert_eq!(
                blanks.len(),
                gap,
                "width {width}: entry {} carries its planned gap",
                planned.index
            );
            for row in blanks {
                assert!(
                    row.trim().is_empty(),
                    "width {width}: entry {}'s gap row stands on the pane: {row:?}",
                    planned.index
                );
            }
        }
    }
    Ok(())
}

// endregion:    --- Pair gaps

// region:    --- Inside margins

/// WHEN a banded card is followed by another card, THEN the band's closing row SHALL
/// be the card's own last row — no pad row is added to its rect — and the row under
/// it SHALL be the manager's one bare gap, with the next call's own row under that.
#[test]
fn test_margins_tool_band_closes_on_its_own_row() -> Result<()> {
    // -- Setup & Fixtures
    let records = session();
    let theme = Theme::from(&ThemeName::CatppuccinMocha.resolve());
    let code_surface = format!(
        "48;2;{};{};{}",
        theme.code_surface.r, theme.code_surface.g, theme.code_surface.b
    );
    let base = format!("48;2;{};{};{}", theme.base.r, theme.base.g, theme.base.b);

    // -- Exec
    let plan = plan(&records, WIDE);
    let rows = frame(&records, WIDE, false, &Theme::default());
    let themed = frame(&records, WIDE, true, &theme);
    let card = entry_block(&plan, 2)?;
    let closing = card.rect.end().saturating_sub(1);

    // -- Check: the band's own margin closes the card, and it is the card's last row.
    assert_eq!(
        card.rect.rows, 9,
        "the card's rect is its nine rows, with no pad row added"
    );
    assert_eq!(
        rows.get(closing),
        Some(&String::new()),
        "the band closes on a blank row: {rows:?}"
    );
    assert_ne!(
        rows.get(closing.saturating_sub(1)),
        Some(&String::new()),
        "the row above it is the diff's own last row: {rows:?}"
    );
    assert!(
        themed
            .get(closing)
            .is_some_and(|row| row.contains(&code_surface)),
        "the band's closing row carries the code surface: {:?}",
        themed.get(closing)
    );

    // -- Check: the manager's bare gap follows the card, and the next call under it.
    let gap = themed.get(card.rect.end()).ok_or("the card's gap row")?;
    assert!(
        gap.contains(&base) && !gap.contains(&code_surface),
        "the card is followed by a bare row on the pane's base: {gap:?}"
    );
    let next = rows
        .get(card.rect.end() + 1)
        .ok_or("the next card follows")?;
    assert!(
        next.contains("read"),
        "the next card's own row stands under the gap: {next:?}"
    );
    Ok(())
}

/// WHEN the frame opens on a user turn, THEN the block SHALL open on its own bled
/// margin: the box is complete wherever it stands — the frame's head, its middle, or
/// alone — and the rows under the margin are the prose and the footer pair.
#[test]
fn test_margins_frame_opens_on_the_user_box() -> Result<()> {
    // -- Setup & Fixtures
    let records = session();
    let footer = footer_row(AGENT, MODEL, WIDE)?;

    // -- Exec
    let rows = frame(&records, WIDE, false, &Theme::default());

    // -- Check
    assert_eq!(
        rows.get(0..5),
        Some(
            &[
                "╎ ".to_string(),
                "╎ user one".to_string(),
                "╎ ".to_string(),
                footer,
                "╎ ".to_string(),
            ][..]
        ),
        "the first block opens on its own margin, prose, footer pair and close: {rows:?}"
    );
    Ok(())
}

// endregion:    --- Inside margins

// region:    --- Outside margins

/// WHEN the session's last entry is a user turn, THEN the frame SHALL close on the
/// block's own bottom margin, and its painted rows SHALL total the plan's own.
#[test]
fn test_margins_frame_closes_on_the_blocks_own_margin() -> Result<()> {
    // -- Exec & Check
    for width in [NARROW, WIDE] {
        let plan = plan(&session(), width);
        let rows = frame(&session(), width, false, &Theme::default());
        assert_eq!(
            trailing_gap(&plan),
            0,
            "the manager adds no row after a user turn"
        );
        assert_eq!(
            rows.len(),
            plan.total_rows,
            "the painted rows are the plan's rows at width {width}"
        );
        assert_eq!(
            rows.last().map(|row| row.trim_end()),
            Some("╎"),
            "the frame's last row is the block's bottom rail at width {width}: {rows:?}"
        );
    }
    Ok(())
}

/// WHEN the last entry is any other family, THEN the frame SHALL close flush: no
/// trailing row on either surface.
#[test]
fn test_margins_frame_closes_flush_after_a_reply() -> Result<()> {
    // -- Setup & Fixtures
    let records = session_ending_on_the_reply();
    let plan = plan(&records, NARROW);

    // -- Exec
    let rows = frame(&records, NARROW, false, &Theme::default());

    // -- Check
    assert_eq!(trailing_gap(&plan), 0, "a reply closes flush");
    assert_eq!(
        rows.len(),
        plan.total_rows,
        "the painted rows are the plan's"
    );
    assert_eq!(
        rows.last(),
        Some(&"  the reply".to_string()),
        "the last row is the reply, not a blank: {rows:?}"
    );
    Ok(())
}

/// WHEN colours are on, THEN the user surface SHALL ride the block's own rows — its
/// margins, its prose and its footer — and no other row: the plane's spacing keeps
/// the pane's background.
#[test]
fn test_margins_user_block_rows_carry_the_user_surface() -> Result<()> {
    // -- Setup & Fixtures
    let records = session();
    let theme = Theme::from(&ThemeName::CatppuccinMocha.resolve());
    let surface = format!(
        "48;2;{};{};{}",
        theme.user_surface.r, theme.user_surface.g, theme.user_surface.b
    );

    // -- Exec & Check
    for width in [NARROW, WIDE] {
        let rows = frame(&records, width, true, &theme);
        let carrying: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.contains(&surface) && row.contains('╎'))
            .map(|(index, _)| index)
            .collect();
        assert_eq!(
            carrying,
            if width == NARROW {
                vec![0, 1, 2, 3, 4, 23, 24, 25, 26, 27]
            } else {
                vec![0, 1, 2, 3, 4, 22, 23, 24, 25, 26]
            },
            "width {width}: the user surface rides the blocks' own rows"
        );
    }
    Ok(())
}

// endregion:    --- Outside margins

// region:    --- Golden

/// WHEN the master session paints, THEN its rows SHALL be the planned ones, in
/// order, at both widths: every block's own rows, every pair's blanks, the band's
/// closing row, and the trailing row that closes the frame.
#[test]
fn test_margins_session_rows_are_the_planned_rows() -> Result<()> {
    // -- Setup & Fixtures
    let records = session();

    // -- Exec & Check
    for width in [NARROW, WIDE] {
        let footer = footer_row(AGENT, MODEL, width)?;
        let rows = frame(&records, width, false, &Theme::default());
        assert_eq!(
            rows,
            expected_rows(&footer, width),
            "the whole frame at width {width}"
        );
    }
    Ok(())
}

/// WHEN the master session is planned, THEN the plan SHALL be the painted frame's
/// own accounting at both widths: every block's rect is exactly the rows its family
/// shaped, and the painted rows SHALL total the plan's.
#[test]
fn test_margins_session_plan_accounts_the_painted_rows() -> Result<()> {
    // -- Setup & Fixtures
    let records = session();
    let fold = fold_records(&records);
    let entries: Vec<&TranscriptEntry> = fold.manager().entries().collect();

    // -- Exec & Check
    for width in [NARROW, WIDE] {
        let ctx = RowContext::new(width, false, 0);
        let plan = plan(&records, width);
        let rows = frame(&records, width, false, &Theme::default());
        let rects: Vec<usize> = plan
            .items
            .iter()
            .filter(|item| item.entry.is_some())
            .map(|item| item.rect.rows)
            .collect();
        let rects_expected: Vec<usize> = if width == NARROW {
            vec![5, 1, 10, 1, 1, 5]
        } else {
            vec![5, 1, 9, 1, 1, 5]
        };
        assert_eq!(
            rects, rects_expected,
            "width {width}: each block is exactly the rows it carries"
        );
        assert_eq!(
            trailing_gap(&plan),
            0,
            "width {width}: the manager closes the frame with no row of its own"
        );
        assert_eq!(
            rows.len(),
            plan.total_rows,
            "width {width}: the painted rows are the plan's"
        );
        for planned in plan.items.iter().filter(|item| item.entry.is_some()) {
            let entry = entries.get(planned.index).ok_or("planned index in range")?;
            assert_eq!(
                planned.rect.rows,
                entry.rows(&ctx).len(),
                "width {width}: rect {} is the rows its family shaped",
                planned.index
            );
        }
    }
    Ok(())
}

// endregion:    --- Golden

// region:    --- Support

/// The master session's whole row vector, with `footer` in both user blocks.
fn expected_rows(footer: &str, width: usize) -> Vec<String> {
    let mut card: Vec<String> = if width == NARROW {
        vec![
            "  ⚙ ✓ edit → src/render.rs (diff) ⏱".to_string(),
            "    40ms".to_string(),
        ]
    } else {
        vec!["  ⚙ ✓ edit → src/render.rs (diff) ⏱ 40ms".to_string()]
    };
    card.extend(
        [
            "",
            "    files=1 +1 -1",
            "    --- a/src/render.rs",
            "    +++ b/src/render.rs",
            "    @@ -1 +1 @@",
            "    -   1      │old",
            "    +        1 │new",
            "",
        ]
        .map(str::to_string),
    );
    let mut rows = vec![
        // The block's own top margin, its prose, the footer's margin row, the
        // footer, and the block's own bottom margin.
        "╎ ".to_string(),
        "╎ user one".to_string(),
        "╎ ".to_string(),
        footer.to_string(),
        "╎ ".to_string(),
        // The pair's one bare gap, then the rail's own row.
        String::new(),
        "  ✻ ✓ Thinking · 1.2s".to_string(),
        String::new(),
    ];
    rows.extend(card);
    rows.extend([
        // The one bare row the manager owes after a banded card.
        String::new(),
        "  ⚙ ✓ read → src/plan.rs ⏱ 12ms".to_string(),
        String::new(),
        "  the reply".to_string(),
        String::new(),
        "╎ ".to_string(),
        "╎ user two".to_string(),
        "╎ ".to_string(),
        footer.to_string(),
        "╎ ".to_string(),
    ]);
    rows
}

// endregion:    --- Support
