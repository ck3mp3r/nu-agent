use super::*;

// ---------------------------------------------------------------------------
// The derived edit body: no invented title or label, stats from the payload
// ---------------------------------------------------------------------------

/// The edit view draws the body its result payload names. It invents no title
/// and no section label — the producer supplies neither — and the stats row is
/// the payload's own counters.
#[test]
fn edit_display_derives_its_body_from_the_result_payload() -> Result<()> {
    // -- Setup & Fixtures
    let diff = "--- a/sample.txt\n+++ b/sample.txt\n@@ -1 +1 @@\n-old\n+new\n";

    // -- Exec: a payload carrying only the path and the diff.
    let mut state = AppState::default();
    reduce_ui(&mut state, started("edit", r#"{"path":"sample.txt"}"#));
    complete_with_result(
        &mut state,
        "edit",
        r#"{"path":"sample.txt"}"#,
        &edit_payload("sample.txt", diff),
    );

    // -- Check: the diff renders, and no title or label row is invented.
    let lines: Vec<String> = state
        .transcript
        .entries()
        .iter()
        .flat_map(extract_all_text_from_entry)
        .collect();
    assert!(lines.iter().any(|line| line.contains("+++ b/sample.txt")));
    assert!(!lines.iter().any(|line| line.contains("edit sample.txt")));
    assert!(!lines.iter().any(|line| line == "sample.txt (diff)"));

    // -- Exec: a payload that also reports its counters.
    let mut stats = AppState::default();
    reduce_ui(&mut stats, started("edit", r#"{"path":"sample.txt"}"#));
    complete_with_result(
        &mut stats,
        "edit",
        r#"{"path":"sample.txt"}"#,
        r#"{"path":"sample.txt","diff":"+new","stats":{"files_changed":1,"insertions":3,"deletions":1}}"#,
    );
    let lines: Vec<String> = stats
        .transcript
        .entries()
        .iter()
        .flat_map(extract_all_text_from_entry)
        .collect();
    assert!(lines.iter().any(|line| line.contains("files=1")));
    Ok(())
}

/// The live fold draws the same card from the same face: a completed `edit`
/// whose outcome text is the diff alone names the call's path and carries the
/// counted stats.
#[test]
fn edit_display_draws_the_face_text_as_the_live_diff_card() -> Result<()> {
    // -- Setup & Fixtures
    let diff = "--- a/sample.txt\n+++ b/sample.txt\n@@ -1 +1 @@\n-old\n+new\n";
    let mut state = AppState::default();
    reduce_ui(&mut state, started("edit", r#"{"path":"sample.txt"}"#));

    // -- Exec
    complete_with_result(&mut state, "edit", r#"{"path":"sample.txt"}"#, diff);

    // -- Check: the diff renders, and the counted stats row is the face's own.
    let lines: Vec<String> = state
        .transcript
        .entries()
        .iter()
        .flat_map(extract_all_text_from_entry)
        .collect();
    assert!(
        lines.iter().any(|line| line.contains("+++ b/sample.txt")),
        "the live card draws the face's diff: {lines:?}"
    );
    assert!(
        lines.iter().any(|line| line == "files=1 +1 -1"),
        "the live card carries the counted stats: {lines:?}"
    );
    Ok(())
}

/// A stored session's outcome text is the face the settle site recorded — the
/// diff alone. Replaying that face draws the same card the live fold draws: the
/// call's path and the counted stats.
#[test]
fn edit_display_replays_the_face_text_as_the_diff_card() -> Result<()> {
    // -- Setup & Fixtures
    let diff = "--- a/sample.txt\n+++ b/sample.txt\n@@ -1 +1 @@\n-old\n+new\n";
    let mut state = AppState::default();

    // -- Exec
    hydrate_by_replay(
        &mut state,
        vec![
            UiMessageSnapshot::new("tool", String::new())
                .with_tool_name("edit".to_string())
                .with_tool_details(
                    Some(r#"{"path":"sample.txt"}"#.to_string()),
                    Some(diff.to_string()),
                    Some(true),
                ),
        ],
        None,
    );

    // -- Check: the diff renders, and the counted stats row is the face's own.
    let lines: Vec<String> = state
        .transcript
        .entries()
        .iter()
        .flat_map(extract_all_text_from_entry)
        .collect();
    assert!(
        lines.iter().any(|line| line.contains("+++ b/sample.txt")),
        "the replayed card draws the face's diff: {lines:?}"
    );
    assert!(
        lines.iter().any(|line| line == "files=1 +1 -1"),
        "the replayed card carries the counted stats: {lines:?}"
    );
    Ok(())
}
