use std::borrow::Cow;
use std::path::Path;

use crate::footer::cut::{compact_token_count, tail_ellipsize};
use crate::footer::{
    CostTotal, FooterFacts, FooterPart, FooterSegment, PWD_BUDGET, UsageFacts, cost_label,
    format_pwd, status_indicator,
};

// region:    --- Fixtures

/// One end's segments as the text a surface draws from them.
fn joined(segments: &[FooterSegment]) -> String {
    segments
        .iter()
        .map(|segment| segment.text.as_str())
        .collect()
}

// endregion: --- Fixtures

// ---------------------------------------------------------------------------
// The indicator
// ---------------------------------------------------------------------------

/// WHEN a turn runs, THE indicator SHALL be the busy spinner's frame at its
/// cadence; WHEN it does not, THE indicator SHALL be the idle glyph.
#[test]
fn test_footer_status_indicator_animates_the_busy_frames() -> Result<()> {
    // -- Exec & Check
    assert_eq!(status_indicator(None), "○");
    assert_eq!(status_indicator(Some(0)), "◐");
    assert_eq!(status_indicator(Some(150)), "◓");
    assert_eq!(status_indicator(Some(450)), "◒", "the third frame");
    assert_eq!(status_indicator(Some(600)), "◐", "the cycle closes");
    Ok(())
}

// ---------------------------------------------------------------------------
// The tail cut
// ---------------------------------------------------------------------------

/// WHEN the input fits, THE cut SHALL be the input; WHEN it does not, THE cut
/// SHALL keep the tail and mark it with the ASCII ellipsis.
#[test]
fn test_footer_tail_ellipsize_keeps_the_tail_with_ascii_mark() -> Result<()> {
    // -- Exec & Check
    assert_eq!(tail_ellipsize("abc", 3), "abc");
    assert_eq!(tail_ellipsize("abcdef", 6), "abcdef");
    assert_eq!(tail_ellipsize("abcdef", 5), "...ef");
    assert_eq!(tail_ellipsize("abcdef", 3), "...");
    assert_eq!(tail_ellipsize("abcdef", 2), "..");
    assert_eq!(tail_ellipsize("abcdef", 0), "");
    Ok(())
}

/// WHEN the input carries control bytes, THE cut SHALL drop them: no segment may
/// hold a byte with no cell of its own.
#[test]
fn test_footer_tail_ellipsize_strips_control_bytes() -> Result<()> {
    // -- Exec & Check
    assert_eq!(tail_ellipsize("a\u{1}b\u{7f}c", 40), "abc");
    Ok(())
}

// ---------------------------------------------------------------------------
// The counts and the money
// ---------------------------------------------------------------------------

/// WHEN a count is printed, THE segment SHALL be whole below a thousand and
/// scaled to one decimal place above it.
#[test]
fn test_footer_compact_token_count_scales_at_a_thousand() -> Result<()> {
    // -- Exec & Check
    assert_eq!(compact_token_count(0), "0");
    assert_eq!(compact_token_count(999), "999");
    assert_eq!(compact_token_count(1_200), "1.2k");
    assert_eq!(compact_token_count(1_000), "1k");
    assert_eq!(compact_token_count(1_500_000), "1.5M");
    assert_eq!(compact_token_count(2_000_000_000), "2000000000");
    Ok(())
}

/// WHEN a session's money is printed, THE label SHALL carry tenths of a cent
/// below a dollar, cents above, and a `+` on a lower bound.
#[test]
fn test_footer_cost_label_marks_a_lower_bound() -> Result<()> {
    // -- Exec & Check
    assert_eq!(cost_label(0.0123, false), "$0.012");
    assert_eq!(cost_label(1.5, false), "$1.50");
    assert_eq!(cost_label(1.5, true), "$1.50+");
    Ok(())
}

// ---------------------------------------------------------------------------
// The working path
// ---------------------------------------------------------------------------

/// WHEN the caller hands the home, THE path label SHALL abbreviate it to `~`;
/// WHEN it hands none, THE label SHALL be the path as it stands.
#[test]
fn test_footer_format_pwd_abbreviates_the_callers_home() -> Result<()> {
    // -- Setup & Fixtures
    let cwd = Path::new("/home/dev/proj");

    // -- Exec & Check
    assert_eq!(format_pwd(cwd, Some("/home/dev")), "~/proj");
    assert_eq!(format_pwd(cwd, None), "/home/dev/proj");
    assert_eq!(format_pwd(cwd, Some("/other")), "/home/dev/proj");
    Ok(())
}

// ---------------------------------------------------------------------------
// The usage tail
// ---------------------------------------------------------------------------

/// WHEN the tail is composed, THE segments SHALL be the total, the share of a
/// known window, the reasoning count a call reported, and the money a priced
/// session carries — each only when its fact is there.
#[test]
fn test_footer_usage_facts_composes_the_tail() -> Result<()> {
    // -- Setup & Fixtures
    let full = UsageFacts {
        latest_total: 1_200,
        window_max: Some(10_000),
        reasoning: Some(40),
        cost: Some(CostTotal {
            total: 0.012,
            lower_bound: false,
        }),
    };
    let bare = UsageFacts::default();

    // -- Exec & Check
    assert_eq!(full.text(), "1.2k (12%) · 40 thinking · $0.012");
    assert_eq!(
        bare.text(),
        "0",
        "an absent count draws the always-drawn zero"
    );
    assert_eq!(
        UsageFacts {
            window_max: Some(0),
            ..UsageFacts::default()
        }
        .text(),
        "0",
        "a zero window is no share"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// The left and right ends
// ---------------------------------------------------------------------------

/// WHEN the left end is composed, THE segments SHALL be the indicator, the
/// agent, the model and the usage tail, with one separator between each pair and
/// none after the indicator.
#[test]
fn test_footer_facts_left_end_segments_and_separators() -> Result<()> {
    // -- Setup & Fixtures
    let facts = FooterFacts {
        busy_millis: None,
        agent: Some(Cow::Borrowed("reviewer")),
        model: "anthropic/x",
        usage: None,
        branch: None,
        cwd: None,
    };

    // -- Exec
    let segments = facts.left(80);

    // -- Check
    let parts: Vec<FooterPart> = segments.iter().map(|segment| segment.part).collect();
    assert_eq!(
        parts,
        [
            FooterPart::Indicator,
            FooterPart::Agent,
            FooterPart::Separator,
            FooterPart::Model
        ]
    );
    assert_eq!(joined(&facts.left(80)), "○ reviewer ┃ anthropic/x");
    Ok(())
}

/// WHEN the pane is narrow, THE agent's budget SHALL be derived first and the
/// model SHALL take the remainder: both are cut from the tail.
#[test]
fn test_footer_facts_left_end_cuts_the_identity_pair_to_the_width() -> Result<()> {
    // -- Setup & Fixtures
    let facts = FooterFacts {
        busy_millis: None,
        agent: Some(Cow::Borrowed("a-long-agent-name")),
        model: "anthropic/a-long-model-name",
        usage: None,
        branch: None,
        cwd: None,
    };

    // -- Exec
    let text = joined(&facts.left(40));

    // -- Check
    assert_eq!(text, "○ a-long-agent-name ┃ ...long-model-name");
    assert!(
        text.chars().count() <= 40,
        "the end fits its budget: {text:?}"
    );
    Ok(())
}

/// WHEN the right end is composed, THE segments SHALL be the branch and the
/// path, one separator between them and none when only one is known.
#[test]
fn test_footer_facts_right_end_segments() -> Result<()> {
    // -- Setup & Fixtures
    let both = FooterFacts {
        busy_millis: None,
        agent: None,
        model: "m",
        usage: None,
        branch: Some("main"),
        cwd: Some("~/proj"),
    };
    let nowhere = FooterFacts {
        branch: None,
        cwd: None,
        ..both.clone()
    };

    // -- Exec & Check
    assert_eq!(joined(&both.right()), "\u{e725} main ┃ ~/proj");
    assert_eq!(both.right().len(), 3, "branch, separator, path");
    assert!(nowhere.right().is_empty(), "an absent fact draws nothing");
    Ok(())
}

/// WHEN the path is longer than its budget, THE working path's segment SHALL cut
/// from the tail.
#[test]
fn test_footer_facts_cwd_segment_cuts_from_the_tail() -> Result<()> {
    // -- Setup & Fixtures
    let long = format!("~/{}", "p".repeat(PWD_BUDGET));
    let facts = FooterFacts {
        busy_millis: None,
        agent: None,
        model: "m",
        usage: None,
        branch: None,
        cwd: Some(&long),
    };

    // -- Exec
    let text = joined(&facts.right());

    // -- Check
    assert_eq!(text.chars().count(), PWD_BUDGET);
    assert!(text.starts_with("..."));
    assert!(text.ends_with('p'));
    Ok(())
}

// ---------------------------------------------------------------------------
// The left end's budget
// ---------------------------------------------------------------------------

/// WHEN both ends fit, THE first row SHALL carry the left end and the right end
/// right-aligned; WHEN they do not, THE first row SHALL be the left end's full-width
/// composition, whose own cut spends the width in the priority order — the identity
/// pair, then the usage tail.
#[test]
fn test_footer_facts_rows_spend_the_width_in_priority_order() -> Result<()> {
    // -- Setup & Fixtures
    let facts = FooterFacts {
        busy_millis: None,
        agent: Some(Cow::Borrowed("reviewer")),
        model: "anthropic/x",
        usage: None,
        branch: Some("main"),
        cwd: Some("~/proj"),
    };
    let left = "○ reviewer ┃ anthropic/x";
    let ends = "\u{e725} main ┃ ~/proj";

    // -- Exec & Check
    let wide = joined(&facts.rows(80).0);
    assert_eq!(
        wide,
        format!(
            "{left}{}{ends}",
            " ".repeat(80 - left.chars().count() - ends.chars().count())
        )
    );
    assert_eq!(
        joined(&facts.rows(40).0),
        "○ reviewer ┃ anthropic/x \u{e725} main ┃ ~/proj"
    );
    assert_eq!(joined(&facts.rows(20).0), "○ reviewer ┃ ...ic/x");
    assert_eq!(joined(&facts.rows(10).0), "○ ...r ┃ .");
    Ok(())
}

/// WHEN no usage tail settled, THE first row SHALL end at the model: no separator
/// closes a segment that is not there.
#[test]
fn test_footer_facts_rows_close_no_empty_segment() -> Result<()> {
    // -- Setup & Fixtures
    let facts = FooterFacts {
        busy_millis: None,
        agent: None,
        model: "anthropic/x",
        usage: None,
        branch: None,
        cwd: None,
    };

    // -- Exec & Check
    assert_eq!(joined(&facts.rows(40).0), "○ anthropic/x");
    Ok(())
}

// ---------------------------------------------------------------------------
// The rows
// ---------------------------------------------------------------------------

/// WHEN both ends fit at the width, THE answer SHALL be one row — the left end, the
/// gap, the right end right-aligned — and no second row.
#[test]
fn test_footer_facts_rows_keep_one_row_when_both_ends_fit() -> Result<()> {
    // -- Setup & Fixtures
    let facts = FooterFacts {
        busy_millis: None,
        agent: Some(Cow::Borrowed("reviewer")),
        model: "anthropic/x",
        usage: None,
        branch: Some("main"),
        cwd: Some("~/proj"),
    };

    // -- Exec
    let (row, under) = facts.rows(40);

    // -- Check
    assert_eq!(
        joined(&row),
        "○ reviewer ┃ anthropic/x \u{e725} main ┃ ~/proj",
        "one row, the right end at its edge"
    );
    assert!(under.is_none(), "nothing was moved to a second row");
    Ok(())
}

/// WHEN the left end's full-width bytes plus the right end exceed the width, THEN
/// the left SHALL paint alone at the full width and the right end SHALL ride the row
/// under it — never dropped.
#[test]
fn test_footer_facts_rows_wrap_the_right_end_under_the_left() -> Result<()> {
    // -- Setup & Fixtures
    let facts = FooterFacts {
        busy_millis: None,
        agent: Some(Cow::Borrowed("reviewer")),
        model: "anthropic/x",
        usage: None,
        branch: Some("main"),
        cwd: Some("~/proj"),
    };

    // -- Exec
    let (left, under) = facts.rows(39);
    let under = under.ok_or("a wrapped right end")?;

    // -- Check
    assert_eq!(
        joined(&left),
        "○ reviewer ┃ anthropic/x",
        "the left keeps the whole width: {left:?}"
    );
    assert_eq!(
        joined(&under),
        "\u{e725} main ┃ ~/proj",
        "the right end moves down whole"
    );
    assert_eq!(
        under.iter().map(|segment| segment.part).collect::<Vec<_>>(),
        [FooterPart::Branch, FooterPart::Separator, FooterPart::Cwd],
        "the branch, the separator and the path"
    );
    Ok(())
}

/// WHEN a right end alone is wider than the width, THEN it SHALL be cut from its
/// front: a right-aligned row is read from its end, so the path it names survives.
#[test]
fn test_footer_facts_rows_cut_an_oversized_right_end_from_its_front() -> Result<()> {
    // -- Setup & Fixtures
    let facts = FooterFacts {
        busy_millis: None,
        agent: Some(Cow::Borrowed("reviewer")),
        model: "anthropic/x",
        usage: None,
        branch: Some("main"),
        cwd: Some("~/proj"),
    };

    // -- Exec
    let (_, under) = facts.rows(10);
    let under = under.ok_or("a wrapped right end")?;

    // -- Check
    assert_eq!(
        joined(&under),
        "n ┃ ~/proj",
        "the cut keeps the end the row reads from"
    );
    assert_eq!(joined(&under).chars().count(), 10, "cut at the width");
    Ok(())
}

/// WHEN a session reported no branch and no path, THEN the answer SHALL be one row
/// and no second one: an absent right end takes no line.
#[test]
fn test_footer_facts_rows_draw_no_second_row_without_a_right_end() -> Result<()> {
    // -- Setup & Fixtures
    let facts = FooterFacts {
        busy_millis: None,
        agent: None,
        model: "anthropic/x",
        usage: None,
        branch: None,
        cwd: None,
    };

    // -- Exec
    let (row, under) = facts.rows(8);

    // -- Check
    assert_eq!(joined(&row), "○ ...c/x", "the left is cut at the width");
    assert!(under.is_none(), "nothing to wrap");
    Ok(())
}

// ---------------------------------------------------------------------------
// Test Support
// ---------------------------------------------------------------------------

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;
