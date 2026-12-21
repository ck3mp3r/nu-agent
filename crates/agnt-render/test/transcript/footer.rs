//! The message footer's width reduction: the model's residual budget, the
//! whole-part slug drops, and the empty-drop rule.

use super::{FooterFacts, stamp_text};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// One stamp every footer fixture shares (2025-12-04T22:13:20Z).
const STAMP: i64 = 1_765_000_000_000;

/// The model slug every cut fixture carries: a path in front of the name.
const SLUG: &str = "githubcopilot/claude-sonnet-4";

/// The fixture stamp as the footer spells it.
fn stamp() -> Result<String> {
    stamp_text(STAMP).ok_or_else(|| "the fixture stamp must spell an instant".into())
}

/// The footer facts of one fixture, each slot set from its argument.
fn footer_facts(
    agent: Option<&str>,
    model: Option<&str>,
    timestamp_millis: Option<i64>,
) -> FooterFacts {
    FooterFacts {
        agent: agent.map(str::to_string),
        model: model.map(str::to_string),
        timestamp_millis,
    }
}

/// WHEN the composed footer fits its budget, THE row SHALL carry every present
/// fact verbatim in the ruled order, right-aligned.
#[test]
fn test_transcript_footer_row_text_keeps_a_composition_that_fits() -> Result<()> {
    // -- Setup & Fixtures
    let facts = footer_facts(Some("coder"), Some(SLUG), Some(STAMP));
    let expected = format!("coder · {SLUG} · {}", stamp()?);

    // -- Exec
    let row = facts.row_text(80);

    // -- Check
    assert_eq!(row, Some(format!("{expected:>80}")));
    Ok(())
}

/// WHEN the model fact exceeds its residual budget and carries `/`, THE row
/// SHALL drop whole leading slug parts with no marker until the rest fits.
#[test]
fn test_transcript_footer_row_text_drops_whole_slug_parts_without_a_mark() -> Result<()> {
    // -- Setup & Fixtures: residual = 36 - stamp 16 - separator 3 = 17, so the
    // 28-column slug loses its leading part and the 15-column name fits whole.
    let facts = footer_facts(None, Some(SLUG), Some(STAMP));
    let expected = format!("claude-sonnet-4 · {}", stamp()?);

    // -- Exec
    let row = facts.row_text(36);

    // -- Check
    assert_eq!(row, Some(format!("{expected:>36}")));
    assert!(
        !expected.contains("..."),
        "a whole-part drop carries no mark"
    );
    Ok(())
}

/// WHEN the last remaining slug part alone exceeds the residual budget, THE row
/// SHALL front-truncate the model with the ASCII mark, as the status footer
/// cuts its model.
#[test]
fn test_transcript_footer_row_text_front_cuts_the_sole_remaining_slug_part() -> Result<()> {
    // -- Setup & Fixtures: residual = 36 - agent 5 - stamp 16 - two separators 6
    // = 9, so the name keeps its tail behind the three-column mark.
    let facts = footer_facts(Some("coder"), Some(SLUG), Some(STAMP));
    let expected = format!("coder · ...nnet-4 · {}", stamp()?);

    // -- Exec
    let row = facts.row_text(36);

    // -- Check
    assert_eq!(
        row,
        Some(expected),
        "the composition fills the 36-column budget"
    );
    Ok(())
}

/// WHEN only the model renders, THE row SHALL spend its whole budget on it: the
/// mark and tail above three columns, dots at three or less, and no row at zero.
#[test]
fn test_transcript_footer_row_text_marks_a_sole_slug_that_cannot_fit() -> Result<()> {
    // -- Setup & Fixtures
    let facts = footer_facts(None, Some(SLUG), None);

    // -- Exec & Check
    assert_eq!(facts.row_text(10), Some("...onnet-4".to_string()));
    assert_eq!(facts.row_text(2), Some("..".to_string()));
    assert_eq!(facts.row_text(0), None, "an empty display drops the model");
    Ok(())
}

/// WHEN the residual budget leaves nothing of the model, THE row SHALL omit the
/// model fact and join the remaining facts with no dangling separator.
#[test]
fn test_transcript_footer_row_text_drops_a_model_with_no_room_left() -> Result<()> {
    // -- Setup & Fixtures: three slots spend 24 - (agent 5 + stamp 16 + two
    // separators 6) < 1, so the model displays nothing; without it the two
    // remaining facts and one separator fit the 24 columns whole.
    let facts = footer_facts(Some("coder"), Some(SLUG), Some(STAMP));
    let expected = format!("coder · {}", stamp()?);

    // -- Exec
    let row = facts.row_text(24);

    // -- Check
    assert_eq!(
        row,
        Some(expected),
        "no segment and no separator left behind"
    );
    Ok(())
}

/// WHEN a composition with no model exceeds the budget, THE row SHALL keep the
/// end-clip guard: one head of the budget, no marker.
#[test]
fn test_transcript_footer_row_text_end_clips_a_composition_without_a_model() -> Result<()> {
    // -- Setup & Fixtures
    let agent = "a".repeat(60);
    let facts = footer_facts(Some(&agent), None, None);

    // -- Exec
    let row = facts.row_text(36);

    // -- Check
    assert_eq!(row, Some("a".repeat(36)));
    Ok(())
}
