//! Message footer render pins: the model slug's width treatment end to end, at
//! the 36-column fixture budget.

use super::super::support::*;
use super::{FOOTER_ROW, STAMP, agent_entry};

/// The model slug every pin carries: a path in front of the model's own name.
const SLUG: &str = "githubcopilot/claude-sonnet-4";

/// WHEN the model slug exceeds its residual budget, THE footer SHALL drop the
/// whole leading slug part, front-cut the remaining name with the ASCII mark,
/// and keep the agent, the stamp, the right alignment, and the one footer row.
#[test]
fn test_widgets_message_footer_front_truncates_the_model_slug() -> Result<()> {
    // -- Setup & Fixtures: residual = 36 - agent 5 - stamp 16 - two separators 6
    // = 9 columns, so the name keeps `...nnet-4`.
    let entry = agent_entry(Some(STAMP), Some(SLUG), Some("coder"));
    let footer = format!("coder · ...nnet-4 · {}", stamp_text(STAMP));

    // -- Exec
    let (backend, rows) = render_at(&entry, 0)?;

    // -- Check
    assert_eq!(
        rows, 5,
        "the block's margins, prose, gap row and one footer row"
    );
    assert_eq!(
        row_text(&backend, FOOTER_ROW).trim_end(),
        format!("╎ {footer:>36}"),
        "the reduced composition fills the 36-column budget"
    );
    Ok(())
}

/// WHEN the model slug loses a whole leading part, THE footer SHALL render the
/// remaining name verbatim with no mark, right-aligned beside the stamp.
#[test]
fn test_widgets_message_footer_drops_a_whole_slug_part_without_a_mark() -> Result<()> {
    // -- Setup & Fixtures: residual = 36 - stamp 16 - one separator 3 = 17, so
    // the 15-column name fits whole after the leading part drops.
    let entry = agent_entry(Some(STAMP), Some(SLUG), None);
    let footer = format!("claude-sonnet-4 · {}", stamp_text(STAMP));

    // -- Exec
    let (backend, rows) = render_at(&entry, 0)?;

    // -- Check
    assert_eq!(rows, 5);
    let row = row_text(&backend, FOOTER_ROW);
    assert_eq!(
        row.trim_end(),
        format!("╎ {footer:>36}"),
        "the whole-part drop carries no mark"
    );
    assert!(!row.contains("..."), "no mark stands where a part dropped");
    Ok(())
}

/// WHEN the residual budget leaves no room for the model, THE footer SHALL omit
/// the model fact and join the agent and the stamp with no dangling separator.
#[test]
fn test_widgets_message_footer_omits_a_model_the_budget_leaves_no_room_for() -> Result<()> {
    // -- Setup & Fixtures: three slots spend 36 - (agent 14 + stamp 16 + two
    // separators 6) = 0, so the model drops; agent and stamp then fit whole.
    let entry = agent_entry(Some(STAMP), Some(SLUG), Some("agent-fourteen"));
    let footer = format!("agent-fourteen · {}", stamp_text(STAMP));

    // -- Exec
    let (backend, rows) = render_at(&entry, 0)?;

    // -- Check
    assert_eq!(rows, 5, "an omitted model keeps the footer's one row");
    assert_eq!(
        row_text(&backend, FOOTER_ROW).trim_end(),
        format!("╎ {footer:>36}"),
        "no separator is left behind for the dropped model"
    );
    Ok(())
}
