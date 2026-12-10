//! The `edit` completion card: the diff face, and the legacy payload's card.
//!
//! A completed `edit` used to store its whole JSON answer as the outcome text.
//! It now stores the diff alone. The drawer reads the legacy shape first, so a
//! stored session replays the card it was recorded with, and derives the
//! counted stats for the plain face. A failed or cancelled `edit` draws no
//! card: its text is the failure sentence, not a diff.

use super::*;
use crate::transcript::ir::DisplayStats;

/// One unified diff over `sample.txt`: two added lines, one removed line, and
/// the two file headers a count must skip.
const EDIT_FACE: &str = "--- a/sample.txt\n+++ b/sample.txt\n@@ -1 +1,2 @@\n-old\n+new\n+extra\n";

/// WHEN the drawer draws a completed `edit` whose outcome text is the plain
/// diff, THEN the card names the call's `path` argument and carries the counted
/// stats: one file, its added and removed lines, and nothing else.
#[test]
fn test_tool_view_edit_body_draws_the_face_as_a_counted_diff_card() -> Result<()> {
    // -- Setup & Fixtures
    let drawn = call("edit", r#"{"path":"sample.txt"}"#);

    // -- Exec
    let display = drawn
        .result_body(Some(EDIT_FACE), ToolStatus::Success)
        .ok_or("an edit face must draw a card")?;

    // -- Check
    let [section] = display.sections.as_slice() else {
        return Err(format!("the card is one section: {display:?}").into());
    };
    assert_eq!(
        section.kind,
        ContentKind::Diff {
            language: "diff".to_string(),
            path: "sample.txt".to_string()
        },
        "the card is a diff over the path the call names"
    );
    assert_eq!(
        section.content, EDIT_FACE,
        "the card carries the face unchanged"
    );
    assert_eq!(
        section.stats,
        Some(DisplayStats {
            files_changed: Some(1),
            insertions: Some(2),
            deletions: Some(1),
            ..DisplayStats::default()
        }),
        "the counted stats are one file and its added and removed lines"
    );
    Ok(())
}

/// WHEN the outcome text parses as the legacy JSON — an object with a string
/// `diff` — THEN the drawer draws the old card with its recorded path and
/// stats, so a session stored before the face change replays unchanged.
#[test]
fn test_tool_view_edit_body_legacy_payload_keeps_the_recorded_card() -> Result<()> {
    // -- Setup & Fixtures: the whole contract response a stored session carries,
    // naming its own path and its own counters.
    let recorded = r#"{"path":"stored.txt","diff":"--- a/stored.txt\n+++ b/stored.txt\n+x\n","stats":{"files_changed":3,"insertions":9,"deletions":4}}"#;
    let drawn = call("edit", r#"{"path":"from-the-call.txt"}"#);

    // -- Exec
    let display = drawn
        .result_body(Some(recorded), ToolStatus::Success)
        .ok_or("a legacy edit payload must draw its card")?;

    // -- Check
    let [section] = display.sections.as_slice() else {
        return Err(format!("the card is one section: {display:?}").into());
    };
    assert_eq!(
        section.kind,
        ContentKind::Diff {
            language: "diff".to_string(),
            path: "stored.txt".to_string()
        },
        "the recorded path wins over the call's argument"
    );
    assert_eq!(
        section.stats,
        Some(DisplayStats {
            files_changed: Some(3),
            insertions: Some(9),
            deletions: Some(4),
            ..DisplayStats::default()
        }),
        "the recorded counters win over the counted ones"
    );
    Ok(())
}

/// WHEN a legacy payload carries no path of its own, THEN the card falls back
/// to the path the call named.
#[test]
fn test_tool_view_edit_body_legacy_payload_without_a_path_uses_the_call() -> Result<()> {
    // -- Setup & Fixtures
    let recorded = r#"{"diff":"+new"}"#;
    let drawn = call("edit", r#"{"path":"from-the-call.txt"}"#);

    // -- Exec
    let display = drawn
        .result_body(Some(recorded), ToolStatus::Success)
        .ok_or("a legacy edit payload must draw its card")?;

    // -- Check
    assert_eq!(
        display.sections[0].kind,
        ContentKind::Diff {
            language: "diff".to_string(),
            path: "from-the-call.txt".to_string()
        },
        "a recorded payload without a path takes the call's own"
    );
    Ok(())
}

/// WHEN the drawer draws a completed `edit` whose status is `Failed` or
/// `Cancelled`, THEN the `result_body` answers no card: the outcome text is the
/// failure sentence, not a diff, so a diff block would draw prose under a false
/// `files=1` row.
#[test]
fn test_tool_view_edit_body_failed_or_cancelled_draws_no_card() -> Result<()> {
    // -- Setup & Fixtures: the live fold's text — the failure sentence — and the
    // legacy JSON a replayed record carries, which is not a diff either.
    let legacy = r#"{"path":"stored.txt","diff":"","stats":{"files_changed":0}}"#;
    let cases = [
        (
            ToolStatus::Failed,
            "edit no change: search string not found in 'a.txt'",
        ),
        (ToolStatus::Cancelled, ""),
        (ToolStatus::Failed, legacy),
    ];

    // -- Exec & Check
    for (status, content) in cases {
        let drawn = call("edit", r#"{"path":"a.txt"}"#);
        assert!(
            drawn.result_body(Some(content), status).is_none(),
            "a {status:?} edit must draw no card, text: {content:?}"
        );
    }
    Ok(())
}
