// region:    --- Modules

#[path = "memo/head_columns.rs"]
mod head_columns;

// endregion: --- Modules

use super::*;

// ---------------------------------------------------------------------------
// Height index — measure()-based (task 53012ecc)
// ---------------------------------------------------------------------------

/// The height index totals the measured rows plus the separator rows the
/// planner's gap rules decide, exposes a viewport-covering block range, and
/// matches the layout row count for wrapping prose.
#[test]
fn memo_totals_windows_and_matches_layout() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    push_user(&mut state, "short line");
    push_assistant(&mut state, "reply");
    let width = 80;

    // -- Exec
    state.transcript.rebuild_memo(width);

    // -- Check: total = measure sum + the pair's bare gap (0 before the first
    // block, 1 between the two prose blocks).
    let measured: usize = state
        .transcript
        .entries()
        .iter()
        .map(|entry| crate::test_support::entry_rows(entry, width))
        .sum();
    assert_eq!(
        state.transcript.total_visual_rows(),
        measured + 1,
        "total_rows must equal measure sum plus the planner's bare gaps"
    );

    // -- Setup & Fixtures: five user blocks.
    let mut windowed = AppState::default();
    for i in 0..5 {
        push_user(&mut windowed, &format!("line {i}"));
    }

    // -- Exec
    windowed.transcript.rebuild_memo(width);

    // -- Check: the plan tiles the frame — entry 0 opens it, and the pair of user
    // blocks owes no row between them, so entry 1's block follows entry 0's own
    // three rows.
    let plan = windowed.transcript.frame_plan();
    let blocks: Vec<_> = plan
        .items
        .iter()
        .filter(|item| item.entry.is_some())
        .collect();
    assert_eq!(blocks.len(), 5, "one block per user turn");
    assert_eq!(blocks[0].rect.row, 0, "the first turn opens the frame");
    assert_eq!(
        blocks[1].rect.row, 3,
        "the second turn follows the first block's own three rows, with no spacer between them"
    );

    // -- Setup & Fixtures: a single long wrapping prose line.
    let mut wrapping = AppState::default();
    let long_line = vec!["abc"; 60].join(" ");
    push_user(&mut wrapping, &long_line);

    // -- Exec & Check: the index matches the block's own rendered rows at every
    // width — its margins included, and no row after it.
    for width in [24usize, 40, 80, 120] {
        wrapping.transcript.rebuild_memo(width);
        let expected = rendered_row_count(&long_line, width);
        assert_eq!(
            wrapping.transcript.total_visual_rows(),
            expected,
            "height index must match the block's own rendered rows at width {width}"
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Height index — incremental maintenance (task 7c4704ca)
// ---------------------------------------------------------------------------

/// Every mutation of the block list keeps the index valid at the indexed width
/// and its total equal to a wholesale rebuild of the same blocks. The store
/// maintains a per-block content-row cache instead of invalidating the index on
/// every push, so a streamed delta no longer forces a full re-measure.
#[test]
fn memo_incremental_matches_wholesale_rebuild() -> Result<()> {
    // -- Setup & Fixtures
    let width = 60;
    let mut state = AppState::default();
    push_user(&mut state, "first user turn");
    push_assistant(&mut state, "assistant reply");
    state.transcript.rebuild_memo(width);

    // -- Exec & Check: a markdown push.
    push_assistant(&mut state, "streamed delta one");
    assert_incremental_matches(&state, width, "after a markdown push")?;

    // -- Exec & Check: a tool push whose diff display takes the code fill (so
    // the entry carries margin rows).
    state.transcript.push_entry(diff_tool_entry());
    assert_incremental_matches(&state, width, "after a tool push")?;

    // -- Exec & Check: a truncate drops the tail.
    state.transcript.truncate(2);
    assert_incremental_matches(&state, width, "after a truncate")?;

    // -- Exec & Check: a truncate to empty.
    state.transcript.truncate(0);
    assert_incremental_matches(&state, width, "after a truncate to empty")?;
    Ok(())
}

/// Cap eviction drains the oldest blocks; the index must stay valid and match a
/// wholesale rebuild of the surviving blocks.
#[test]
fn memo_incremental_survives_cap_eviction() -> Result<()> {
    // -- Setup & Fixtures
    let width = 60;
    let mut state = AppState::default();
    push_user(&mut state, "seed");
    state.transcript.rebuild_memo(width);

    // -- Exec: push past the cap so the oldest entries are evicted.
    for i in 0..MAX_TRANSCRIPT_ENTRIES {
        push_assistant(&mut state, &format!("line {i}"));
    }

    // -- Check: the store holds exactly the cap, and the index still matches a
    // wholesale rebuild of the survivors.
    assert_eq!(state.transcript.entries().len(), MAX_TRANSCRIPT_ENTRIES);
    assert_incremental_matches(&state, width, "after cap eviction")?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Height index — geometry against the backend measure
// ---------------------------------------------------------------------------

/// Every entry's rows come from the backend the pane paints with, so the index
/// is a pure function of the entries and the width: the total is the measure
/// sum plus the planner's gap rows, and block 1 starts after block 0's
/// measured rows. The measure reads no theme data by construction — the
/// backend's `measure` takes no theme.
#[test]
fn memo_rows_match_backend_measure() -> Result<()> {
    // -- Setup & Fixtures
    let width = 40;
    let long_prose = vec!["abc"; 60].join(" ");
    let mut prose = AppState::default();
    push_user(&mut prose, &long_prose);
    push_assistant(&mut prose, "reply");
    prose.transcript.rebuild_memo(width);
    let entries = prose.transcript.entries();
    let first = entries.first().ok_or("should have entry 0")?;

    // -- Exec & Check: the total is the measure sum plus the one bare gap
    // (user → assistant), and entry 1's block starts after those rows — the gap
    // before entry 1 is the plan's own spacer block, not the entry's.
    let measured: usize = entries
        .iter()
        .map(|entry| crate::test_support::entry_rows(entry, width))
        .sum();
    assert_eq!(
        prose.transcript.total_visual_rows(),
        measured + 1,
        "total rows must equal the measure sum plus the bare gap"
    );
    let plan = prose.transcript.frame_plan();
    let blocks: Vec<_> = plan
        .items
        .iter()
        .filter(|item| item.entry.is_some())
        .collect();
    let second = blocks.get(1).ok_or("the reply is planned")?;
    assert_eq!(
        second.rect.row,
        crate::test_support::entry_rows(first, width) + 1,
        "entry 1's block follows entry 0's rows and the pair's one bare gap"
    );
    Ok(())
}

// -- Test Support

/// Assert the store's plan is valid at `width`, its total equals a wholesale
/// rebuild of the same blocks, and the whole frame plan of both stores is
/// identical. The plan IS the geometry — every rect, every spacer row and the
/// total — so comparing it pins the splice POSITION as well as the row count: a
/// wrong-position splice keeps the total equal while relocating rows.
///
/// The comparison settles the index first, exactly as the paint does: a push
/// hands its entry to the frame's deferred measure, so the rows a pushed entry
/// adds are the frame's to count.
fn assert_incremental_matches(state: &AppState, width: usize, context: &str) -> Result<()> {
    assert!(
        state.transcript.memo_valid(width),
        "index must stay valid {context}"
    );
    let mut settled = state.transcript.clone();
    settled.ensure_memo(width);
    let mut wholesale = state.transcript.clone();
    wholesale.rebuild_memo(width);
    assert_eq!(
        settled.total_visual_rows(),
        wholesale.total_visual_rows(),
        "incremental total must equal a wholesale rebuild {context}"
    );
    assert_eq!(
        settled.frame_plan(),
        wholesale.frame_plan(),
        "incremental frame plan must equal a wholesale rebuild {context}"
    );
    Ok(())
}

/// A tool entry whose result is a diff display, so the entry takes the code
/// fill and its margin rows.
fn diff_tool_entry() -> TranscriptEntry {
    let display = Display {
        title: Some("edit".to_string()),
        sections: vec![DisplaySection {
            label: Some("src/main.rs".to_string()),
            kind: ContentKind::Diff {
                language: "rust".to_string(),
                path: "src/main.rs".to_string(),
            },
            content: "@@ -1,2 +1,2 @@\n-old line\n+new line\n".to_string(),
            stats: None,
        }],
    };
    TranscriptEntry::Tool(ToolEntry {
        call: ToolCall::new(
            ToolName("edit".to_string()),
            agnt_runtime::tools::handler::ToolSource::Unknown,
            r#"{"path":"src/main.rs"}"#,
        ),
        preview: None,
        result: Some(display),
        status: ItemStatus::Done,
        elapsed_millis: None,
        requested_seconds: None,
    })
}
