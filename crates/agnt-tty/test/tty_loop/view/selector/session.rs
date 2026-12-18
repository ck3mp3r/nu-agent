//! The session table's goldens: the day heads, the two-space step under them, and the
//! empty cell an untitled session draws.

use crate::tty_loop::selector::{SelectorKind, SelectorModel};
use crate::tty_loop::view::view_selector;

use super::super::support::{NOW, WIDE, idle, paint};
use super::support::{day_before, day_label_before, session_option, today};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the session pool paints, THEN the block groups its rows under one head per day —
/// today and yesterday by name, an earlier day by its date — and every row is the stored
/// title one step in under its head.
#[test]
fn test_view_selector_paints_the_session_days() -> Result<()> {
    // -- Setup & Fixtures
    let selector = SelectorModel::new(
        SelectorKind::Session,
        vec![
            session_option("sess-1", Some(today()), Some("the plan")),
            session_option("sess-2", Some(today()), Some("the second plan")),
            session_option("sess-3", Some(day_before(1)), Some("last night's call")),
            session_option("sess-4", Some(day_before(30)), Some("an old session")),
        ],
    );

    // -- Exec
    let block = view_selector(&selector, &idle(), WIDE, &paint(), NOW);

    // -- Check
    let expected = [
        "Query:".to_string(),
        "  Today".to_string(),
        "❯   the plan".to_string(),
        "    the second plan".to_string(),
        "  Yesterday".to_string(),
        "    last night's call".to_string(),
        format!("  {}", day_label_before(30)),
        "    an old session".to_string(),
    ]
    .join("\n");
    assert_eq!(block, expected);
    Ok(())
}

/// WHEN a session's record holds no instant, THEN it groups under no head and follows the
/// dated rows: a row with no day is not a day of its own.
#[test]
fn test_view_selector_gives_an_undated_session_no_head() -> Result<()> {
    // -- Setup & Fixtures
    let selector = SelectorModel::new(
        SelectorKind::Session,
        vec![
            session_option("sess-1", Some(today()), Some("the plan")),
            session_option("sess-2", None, Some("no stamp")),
            session_option("sess-3", None, Some("no stamp either")),
        ],
    );

    // -- Exec
    let block = view_selector(&selector, &idle(), WIDE, &paint(), NOW);

    // -- Check
    let expected = [
        "Query:",
        "  Today",
        "❯   the plan",
        "    no stamp",
        "    no stamp either",
    ]
    .join("\n");
    assert_eq!(
        block, expected,
        "one head, and no head for the undated rows"
    );
    Ok(())
}

/// WHEN a session carries no title, THEN its cell stays empty — never an invented label —
/// and the block draws the marker's row alone.
#[test]
fn test_view_selector_keeps_an_untitled_session_cell_empty() -> Result<()> {
    // -- Setup & Fixtures
    let selector = SelectorModel::new(
        SelectorKind::Session,
        vec![
            session_option("sess-1", Some(today()), Some("the plan")),
            session_option("sess-2", Some(today()), None),
        ],
    );

    // -- Exec
    let block = view_selector(&selector, &idle(), WIDE, &paint(), NOW);

    // -- Check
    let lines: Vec<&str> = block.split('\n').collect();
    assert_eq!(lines.get(3).copied(), Some(""), "an untitled cell is blank");
    assert!(
        !block.contains("sess-"),
        "the row never spells an id in place of a title: {block:?}"
    );
    Ok(())
}

/// WHEN a title is wider than the block, THEN the cell is cut with an ellipsis and the two-
/// space step is kept: the indent survives the cut.
#[test]
fn test_view_selector_ellipsizes_a_session_title() -> Result<()> {
    // -- Setup & Fixtures
    let title = "t".repeat(120);
    let selector = SelectorModel::new(
        SelectorKind::Session,
        vec![session_option("sess-1", Some(today()), Some(&title))],
    );

    // -- Exec
    let block = view_selector(&selector, &idle(), WIDE, &paint(), NOW);

    // -- Check
    let row = block.lines().nth(2).ok_or("a row")?;
    assert!(row.starts_with("❯   t"), "the step is kept: {row:?}");
    assert!(row.ends_with('…'), "the title is cut: {row:?}");
    assert_eq!(
        crate::tty_loop::paint::display_width(row),
        usize::from(WIDE),
        "the row fills the width and never past it: {row:?}"
    );
    Ok(())
}
