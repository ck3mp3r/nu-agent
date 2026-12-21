//! The message family's goldens: the rail, the wrap, the surface and the footer.

use agnt_render::catalog::LaneKind;
use agnt_render::transcript::ir::MessageRole;
use chrono::{DateTime, Local};

use super::{
    Result, STAMP, WIDTH, bg_runs, framed_rows, framed_styled_rows, message, mocha, prose_budget,
    rows, stamped, styled_rows,
};

/// How the footer's stamp reads, spelled here as the entry spells it, so the
/// golden is the composition and not the machine's time zone.
const STAMP_FORMAT: &str = "%Y-%m-%d %H:%M";

fn stamp_text(millis: i64) -> Result<String> {
    let stamp = DateTime::from_timestamp_millis(millis).ok_or("the fixture stamp is an instant")?;
    Ok(stamp.with_timezone(&Local).format(STAMP_FORMAT).to_string())
}

// ---------------------------------------------------------------------------
// The rail
// ---------------------------------------------------------------------------

/// WHEN a user turn wraps, THEN every row SHALL keep the rail: the lane's own
/// marker on the row that opens the block and on each continuation.
#[test]
fn test_entries_message_user_keeps_the_rail_on_every_row() -> Result<()> {
    // -- Setup & Fixtures
    let entry = message(
        MessageRole::User,
        "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu",
    );

    // -- Exec
    let rows = rows(&entry, WIDTH);

    // -- Check
    assert!(rows.len() > 1, "the fixture must wrap: {rows:?}");
    for row in &rows {
        assert!(row.starts_with("╎ "), "every row keeps the rail: {row:?}");
    }
    Ok(())
}

/// WHEN an assistant turn draws, THEN its rows SHALL open with the prose lane's
/// blank gutter: untinted, no rail, no surface.
#[test]
fn test_entries_message_assistant_is_untinted_prose() -> Result<()> {
    // -- Setup & Fixtures
    let entry = message(MessageRole::Assistant, "Hello there");

    // -- Exec
    let rows = rows(&entry, WIDTH);

    // -- Check
    assert_eq!(rows, ["  Hello there"]);
    Ok(())
}

// ---------------------------------------------------------------------------
// The footer
// ---------------------------------------------------------------------------

/// WHEN a user turn carries the three footer facts, THEN the block SHALL close
/// with the footer pair inside its own margins: the top margin, the prose, the
/// blank margin row, the right-aligned dimmed composition `agent · model · stamp`,
/// and the bottom margin.
#[test]
fn test_entries_message_footer_pair_closes_a_stamped_turn() -> Result<()> {
    // -- Setup & Fixtures
    let entry = stamped(
        MessageRole::User,
        "Hello there",
        Some(STAMP),
        Some("gpt-5"),
        Some("coder"),
    );
    let budget = prose_budget(LaneKind::User, WIDTH);
    let footer = format!("coder · gpt-5 · {}", stamp_text(STAMP)?);

    // -- Exec
    let rows = rows(&entry, WIDTH);

    // -- Check: the block's own margins, then the prose, the margin row and the
    // footer between them.
    assert_eq!(
        rows.len(),
        5,
        "the block's margins, the prose and the footer's pair"
    );
    assert_eq!(
        rows[0].trim_end(),
        "╎",
        "the block opens on its own bled margin"
    );
    assert_eq!(rows[1], "╎ Hello there");
    assert_eq!(
        rows[2].trim_end(),
        "╎",
        "the margin row is blank beside the rail"
    );
    assert_eq!(
        rows[3],
        format!("╎ {footer:>budget$}"),
        "the footer is right-aligned in the content budget"
    );
    assert_eq!(
        rows[4].trim_end(),
        "╎",
        "the block closes on its own bled margin"
    );
    Ok(())
}

/// WHEN a stamped user turn stands as the frame's only entry, THEN the block SHALL
/// read as its own five rows at every width: its top bled margin, the prose, the
/// blank margin row, the `agent · model · stamp` row, and its bottom bled margin —
/// the `╎` gutter on all five rows, so the rail reads as one column down the box.
/// The frame adds no row of its own, so the box is the same at the list's head and
/// in its middle.
#[test]
fn test_golden_user_block_reads_as_the_ruled_box() -> Result<()> {
    // -- Setup & Fixtures
    let entry = stamped(
        MessageRole::User,
        "Hello there",
        Some(STAMP),
        Some("gpt-5"),
        Some("coder"),
    );
    let footer = format!("coder · gpt-5 · {}", stamp_text(STAMP)?);

    // -- Exec & Check: the gallery's width and a wide pane.
    for width in [WIDTH, 120] {
        let budget = prose_budget(LaneKind::User, width);
        let rows = framed_rows(&entry, width);
        assert_eq!(rows.len(), 5, "the ruled box at width {width}: {rows:?}");
        assert_eq!(
            rows[0].trim_end(),
            "╎",
            "the block's top margin at width {width}"
        );
        assert_eq!(rows[1], "╎ Hello there", "the prose at width {width}");
        assert_eq!(
            rows[2].trim_end(),
            "╎",
            "the blank margin row at width {width}"
        );
        assert_eq!(
            rows[3],
            format!("╎ {footer:>budget$}"),
            "the stamp row at width {width}"
        );
        assert_eq!(
            rows[4].trim_end(),
            "╎",
            "the block's bottom margin is its own last row at width {width}"
        );

        // The rail on every rail row, so the gutter is one column down the block.
        let painted = framed_styled_rows(&entry, width, &mocha());
        for (index, row) in painted.iter().enumerate() {
            assert!(
                row.contains('╎'),
                "rail row {index} keeps the gutter at width {width}: {row:?}"
            );
        }
    }
    Ok(())
}

/// WHEN a footer fact is absent, THEN the composition SHALL skip it and keep the
/// ruled order of the ones that remain — no separator where nothing was skipped.
#[test]
fn test_entries_message_footer_renders_only_the_present_facts() -> Result<()> {
    // -- Setup & Fixtures
    let budget = prose_budget(LaneKind::User, WIDTH);
    let cases = [
        (Some(STAMP), None, None, stamp_text(STAMP)?),
        (None, Some("gpt-5"), None, "gpt-5".to_string()),
        (None, None, Some("coder"), "coder".to_string()),
        (
            None,
            Some("gpt-5"),
            Some("coder"),
            "coder · gpt-5".to_string(),
        ),
    ];

    // -- Exec & Check
    for (millis, model, agent, expected) in cases {
        let entry = stamped(MessageRole::User, "Hello there", millis, model, agent);
        let rows = rows(&entry, WIDTH);
        assert_eq!(
            rows.get(3),
            Some(&format!("╎ {expected:>budget$}")),
            "the composition of {millis:?}/{model:?}/{agent:?}"
        );
    }
    Ok(())
}

/// WHEN a composition with no model fact is wider than the budget, THEN the row
/// SHALL end-clip at the budget: no wrap, no second row, no marker, and the
/// right margin stays clear.
#[test]
fn test_entries_message_footer_clips_at_the_budget() -> Result<()> {
    // -- Setup & Fixtures: an agent identity far wider than the content budget.
    let agent = "a".repeat(60);
    let entry = stamped(MessageRole::User, "Hello there", None, None, Some(&agent));
    let budget = prose_budget(LaneKind::User, WIDTH);

    // -- Exec
    let rows = rows(&entry, WIDTH);

    // -- Check
    assert_eq!(
        rows.len(),
        5,
        "a clipped footer still costs the block's margins and its own rows"
    );
    assert_eq!(rows[3], format!("╎ {}", "a".repeat(budget)));
    Ok(())
}

/// WHEN the entry carries no fact, THEN no footer SHALL draw: the block is its
/// own two margins and its prose, and the measure says so.
#[test]
fn test_entries_message_without_facts_has_no_footer() -> Result<()> {
    // -- Setup & Fixtures
    let entry = message(MessageRole::User, "Hello there");

    // -- Exec
    let rows = rows(&entry, WIDTH);

    // -- Check
    assert_eq!(rows, ["╎ ", "╎ Hello there", "╎ "]);
    Ok(())
}

/// WHEN an assistant turn carries the same facts, THEN no footer SHALL draw: its
/// footer would describe the prompt, not the reply.
#[test]
fn test_entries_message_assistant_stamped_has_no_footer() -> Result<()> {
    // -- Setup & Fixtures
    let entry = stamped(
        MessageRole::Assistant,
        "Hello there",
        Some(STAMP),
        Some("gpt-5"),
        Some("coder"),
    );

    // -- Exec
    let rows = rows(&entry, WIDTH);

    // -- Check
    assert_eq!(rows, ["  Hello there"]);
    Ok(())
}

// ---------------------------------------------------------------------------
// The surface
// ---------------------------------------------------------------------------

/// WHEN a stamped turn paints with colours on, THEN the margin row, the footer
/// row and the prose SHALL all sit on the user surface, and the footer SHALL wear
/// the muted ink.
#[test]
fn test_entries_message_footer_paints_the_user_surface() -> Result<()> {
    // -- Setup & Fixtures
    let theme = mocha();
    let entry = stamped(
        MessageRole::User,
        "Hello there",
        Some(STAMP),
        Some("gpt-5"),
        None,
    );
    let surface = format!(
        "48;2;{};{};{}",
        theme.user_surface.r, theme.user_surface.g, theme.user_surface.b
    );
    let muted = format!(
        "\x1b[38;2;{};{};{};",
        theme.muted.r, theme.muted.g, theme.muted.b
    );

    // -- Exec
    let rows = styled_rows(&entry, WIDTH, &theme);

    // -- Check
    assert_eq!(rows.len(), 5);
    for (index, row) in rows.iter().enumerate() {
        assert!(
            row.contains("38;2;") && bg_runs(row).iter().all(|run| *run == surface),
            "row {index} sits on the user surface: {row:?}"
        );
    }
    assert!(
        rows[3].contains(&muted),
        "the footer wears the muted ink: {:?}",
        rows[3]
    );
    Ok(())
}
