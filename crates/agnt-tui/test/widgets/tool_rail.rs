//! The tool rail: what the row above the content says.
//!
//! A call whose entry carries content — a card, or the completion body that
//! replaced it — draws the content below a compact identity rail, because the
//! content says what the arguments summary would have said. Every other call
//! keeps the drawn call line, whose text is where its arguments show.

use super::support::*;
use agnt_render::transcript::renderer::ItemStatus;

// ---------------------------------------------------------------------------
// The rail's key
// ---------------------------------------------------------------------------

/// WHEN a call whose rail would be the raw-arguments summary carries its card,
/// THE rail SHALL print the tool's name alone: no arrow, no arguments text.
#[test]
fn test_widgets_tool_rail_is_the_identity_when_a_card_rides() -> Result<()> {
    // -- Setup & Fixtures
    let entry = plugin_entry(Some(plain_display("graph TD")), None, ItemStatus::Done);

    // -- Exec
    let (backend, rows) = render_at(&entry, 0)?;

    // -- Check: the rail, then the card's row.
    assert_eq!(rows, 2, "rail plus the card's one row");
    assert_eq!(row_text(&backend, 0).trim_end(), "  ⚙ ✓ write_diagram");
    Ok(())
}

/// WHEN the same call has completed and the body replaced the card, THE rail
/// SHALL still print the tool's name alone.
#[test]
fn test_widgets_tool_rail_is_the_identity_when_the_body_rides() -> Result<()> {
    // -- Setup & Fixtures
    let entry = plugin_entry(None, Some(plain_display("graph TD")), ItemStatus::Done);

    // -- Exec
    let (backend, _rows) = render_at(&entry, 0)?;

    // -- Check
    assert_eq!(row_text(&backend, 0).trim_end(), "  ⚙ ✓ write_diagram");
    Ok(())
}

/// WHEN the same call carries no content, THE rail SHALL keep the drawn call
/// line: the arguments summary is all the row has to say.
#[test]
fn test_widgets_tool_rail_keeps_the_summary_without_content() -> Result<()> {
    // -- Setup & Fixtures
    let entry = plugin_entry(None, None, ItemStatus::Done);

    // -- Exec
    let (backend, rows) = render_at(&entry, 0)?;

    // -- Check: the summary is drawn, wrapped across the rows the rail takes.
    let text: String = (0..u16::try_from(rows)?)
        .map(|y| row_text(&backend, y))
        .collect();
    assert!(
        text.contains(r#"{"content":"graph TD"}"#),
        "the preview-less rail keeps the arguments summary; got {text:?}"
    );
    Ok(())
}

/// WHEN a tailored builtin carries its card, THE rail SHALL keep the tailored
/// line: the path it names is already the identity a reader needs, and it sits
/// on the payload row under the name.
#[test]
fn test_widgets_tool_rail_keeps_the_tailored_line_for_edit() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool_entry(Some(diff_display("--- a\n+++ b\n")), None, ItemStatus::Done);

    // -- Exec
    let (backend, _rows) = render_at(&entry, 0)?;

    // -- Check
    assert_eq!(row_text(&backend, 0).trim_end(), "  ⚙ ✓ read");
    assert_eq!(row_text(&backend, 1).trim_end(), "    → a.rs");
    Ok(())
}
