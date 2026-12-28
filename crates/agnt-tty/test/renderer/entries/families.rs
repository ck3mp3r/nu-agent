//! The task, notice, banner and reasoning goldens, plus the law every family
//! shares: its count is the rows it paints.

use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::render::{FamilyRender, RowContext};
use agnt_render::transcript::renderer::ItemStatus;

use super::{Result, WIDTH, banner, message, notice, paint, reasoning, rows, task};

// ---------------------------------------------------------------------------
// The task family
// ---------------------------------------------------------------------------

/// WHEN a task draws, THEN its line SHALL be the name in emphasis, the `·`, the
/// subject in muted, and the status glyph in the head's indicator column.
#[test]
fn test_entries_task_line_is_the_name_and_its_subject() -> Result<()> {
    // -- Setup & Fixtures
    let entry = task("auto", ItemStatus::Done);

    // -- Exec
    let rows = rows(&entry, WIDTH);

    // -- Check
    assert_eq!(rows, ["  ≡ ✓ Compaction · auto"]);
    Ok(())
}

/// WHEN a task wraps, THEN every continuation row SHALL take the lane's blank
/// marker and no glyph: the indicator belongs to the line's first row.
#[test]
fn test_entries_task_wrapped_rows_blank_the_glyph() -> Result<()> {
    // -- Setup & Fixtures
    let entry = task(
        "a subject long enough to wrap well past a narrow width",
        ItemStatus::InProgress,
    );

    // -- Exec
    let rows = rows(&entry, 24);

    // -- Check
    let first = rows.first().ok_or("the line opens the entry")?;
    assert!(
        first.starts_with("  ≡ "),
        "the first row draws the glyph: {first:?}"
    );
    for row in rows.iter().skip(1) {
        assert!(
            row.starts_with("    "),
            "a continuation row blanks it: {row:?}"
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// The notice family
// ---------------------------------------------------------------------------

/// WHEN a notice draws, THEN its rows SHALL sit on the system lane with the
/// `·` marker and no surface.
#[test]
fn test_entries_notice_rows_are_the_system_lane() -> Result<()> {
    // -- Setup & Fixtures
    let entry = notice("the session is recorded");

    // -- Exec
    let rows = rows(&entry, WIDTH);

    // -- Check
    assert_eq!(rows, ["  · the session is recorded"]);
    Ok(())
}

/// WHEN an empty notice draws, THEN it SHALL still be one row: a line with
/// nothing to say is a row, not a hole in the frame.
#[test]
fn test_entries_notice_empty_is_one_row() -> Result<()> {
    // -- Setup & Fixtures
    let entry = notice("");

    // -- Exec
    let rows = rows(&entry, WIDTH);

    // -- Check
    assert_eq!(rows.len(), 1, "an empty notice keeps its row: {rows:?}");
    assert_eq!(rows[0].trim_end(), "  ·");
    Ok(())
}

// ---------------------------------------------------------------------------
// The banner family
// ---------------------------------------------------------------------------

/// WHEN a banner draws, THEN its row SHALL center the head with its own words:
/// the one lane that does not start at column zero.
#[test]
fn test_entries_banner_rows_center_their_head() -> Result<()> {
    // -- Setup & Fixtures
    let entry = banner("nu-agent");

    // -- Exec
    let rows = rows(&entry, WIDTH);

    // -- Check
    assert_eq!(rows, [format!("{}{}", " ".repeat(18), "nu-agent")]);
    Ok(())
}

// ---------------------------------------------------------------------------
// The reasoning family
// ---------------------------------------------------------------------------

/// WHEN a settled rail draws closed, THEN its one line SHALL be the name and the
/// elapsed measure, and its thinking text SHALL not reach a row.
#[test]
fn test_entries_reasoning_closed_rail_is_the_one_line() -> Result<()> {
    // -- Setup & Fixtures
    let entry = reasoning(Some("the seams settled"), Some(1_200));

    // -- Exec
    let rows = rows(&entry, WIDTH);

    // -- Check
    assert_eq!(rows, ["  ✻ ✓ Thinking · ⏱ 1.2s"]);
    Ok(())
}

/// WHEN the surface has the rail open, THEN its thinking text SHALL draw under
/// the one-liner on the lane's continuation head, and the count SHALL grow by
/// exactly those rows.
#[test]
fn test_entries_reasoning_open_rail_draws_its_text() -> Result<()> {
    // -- Setup & Fixtures
    let entry = reasoning(Some("first thought\nsecond thought"), None);

    // -- Exec
    let closed = rows(&entry, WIDTH);
    let opened = paint(
        &entry,
        WIDTH,
        true,
        0,
        false,
        &agnt_render::Theme::default(),
    );

    // -- Check
    assert_eq!(closed, ["  ✻ ✓ Thinking"]);
    assert_eq!(opened.len(), closed.len() + 2, "two text rows join it");
    assert_eq!(opened[1], "    first thought");
    assert_eq!(opened[2], "    second thought");
    assert_eq!(
        entry.rows(&RowContext::new(WIDTH, true, 0)).len(),
        opened.len(),
        "the open rail measures the rows it paints"
    );
    assert_eq!(
        entry.rows(&RowContext::new(WIDTH, false, 0)).len(),
        closed.len()
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// The shared laws
// ---------------------------------------------------------------------------

/// WHEN any family measures, THEN its count SHALL be the rows its own `rows`
/// answers: the plan measures through one and paints through the other.
#[test]
fn test_entries_every_family_measures_its_own_rows() -> Result<()> {
    // -- Setup & Fixtures
    let entries = [
        message(agnt_render::transcript::ir::MessageRole::User, "a prompt"),
        message(
            agnt_render::transcript::ir::MessageRole::Assistant,
            "an answer with enough words to wrap at a narrow width",
        ),
        task("auto", ItemStatus::Done),
        reasoning(Some("a rail"), Some(30)),
        notice("a system line"),
        banner("nu-agent"),
    ];

    // -- Exec & Check
    for entry in &entries {
        for width in [8usize, 24, WIDTH] {
            assert_eq!(
                entry.rows(&RowContext::new(width, false, 0)).len(),
                rows(entry, width).len(),
                "{entry:?} counts the rows it paints at {width}"
            );
        }
    }
    Ok(())
}

/// WHEN the dispatcher draws an entry, THEN it SHALL answer exactly the family's
/// own rows: no cell, no margin and no head is its own.
#[test]
fn test_entries_dispatcher_adds_no_row_of_its_own() -> Result<()> {
    // -- Setup & Fixtures
    let entries = [
        message(agnt_render::transcript::ir::MessageRole::User, "a prompt"),
        task("auto", ItemStatus::Done),
        reasoning(Some("a rail"), Some(30)),
        notice("a system line"),
        banner("nu-agent"),
    ];

    // -- Exec & Check
    let ctx = RowContext::new(WIDTH, false, 0);
    for entry in &entries {
        let dispatched = entry.rows(&ctx);
        let family = match entry {
            TranscriptEntry::Message(family) => family.rows(&ctx),
            TranscriptEntry::Task(family) => family.rows(&ctx),
            TranscriptEntry::Reasoning(family) => family.rows(&ctx),
            TranscriptEntry::Notice(family) => family.rows(&ctx),
            TranscriptEntry::Banner(family) => family.rows(&ctx),
            TranscriptEntry::Tool(family) => family.rows(&ctx),
        };
        assert_eq!(
            dispatched, family,
            "the dispatcher answers the family's own rows for {entry:?}"
        );
    }
    Ok(())
}
