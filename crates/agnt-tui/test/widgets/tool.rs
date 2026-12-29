use super::support::*;
use agnt_render::transcript::entry::{ToolEntry, TranscriptEntry};
use agnt_render::transcript::ir::ToolName;
use agnt_render::transcript::renderer::ItemStatus;
use agnt_runtime::protocol::events::{SessionRecord, ToolCall, ToolOutcome};

use crate::runtime::RuntimeCoordinator;
use crate::state::AppState;
use crate::test_support::{
    fold_record, reload_log, reloaded_tool, reloaded_turn_end, tool_completed, tool_started,
};

// ---------------------------------------------------------------------------
// Call line
// ---------------------------------------------------------------------------

/// WHEN the tool widget renders a bare call, THE call's rows SHALL carry the
/// lane prefix, the status glyph and the name in text on the first row and the
/// arrowed payload muted under it — on no surface at all.
#[test]
fn test_widgets_tool_call_line_is_untinted() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool_entry(None, None, ItemStatus::Done);
    let theme = test_theme();

    // -- Exec
    let (backend, rows) = render_at(&entry, 0)?;

    // -- Check
    assert_eq!(rows, 2, "a bare call is its name row and its payload row");
    assert_eq!(row_text(&backend, 0).trim_end(), "  ⚙ ✓ read");
    assert_eq!(row_text(&backend, 1).trim_end(), "    → a.rs");
    assert!(
        is_untinted(cell_bg(&backend, 0, 0)),
        "the call line is untinted"
    );
    assert!(is_untinted(cell_bg(&backend, WIDTH - 1, 0)));
    assert!(is_untinted(cell_bg(&backend, WIDTH - 1, 1)));
    assert_eq!(cell_fg(&backend, 6, 0), Some(terminal(theme.text)));
    assert_eq!(cell_fg(&backend, 6, 1), Some(terminal(theme.muted)));
    Ok(())
}

// ---------------------------------------------------------------------------
// `nu` rail timing line
// ---------------------------------------------------------------------------

/// WHEN a `nu` call is still running live, THE rail SHALL read the bound it was
/// given; WHEN the call settles with a measure, THE rail SHALL read the time it
/// took; WHEN it carries neither, THE rail SHALL read the name alone.
#[test]
fn test_widgets_tool_nu_rail_reads_the_measure_or_the_bound() -> Result<()> {
    // -- Setup & Fixtures: the same call, running, settled, and quiet.
    let nu_entry = |status: ItemStatus, elapsed_millis: Option<u64>, requested: Option<u64>| {
        TranscriptEntry::Tool(ToolEntry {
            call: ToolCall::new(
                ToolName("nu".to_string()),
                agnt_runtime::tools::handler::ToolSource::Builtin,
                r#"{"command":"ls","timeout_seconds":30}"#,
            ),
            preview: None,
            result: None,
            status,
            elapsed_millis,
            requested_seconds: requested,
        })
    };

    // -- Exec
    let (running, _) = render_at(&nu_entry(ItemStatus::InProgress, None, Some(30)), 0)?;
    let (settled, _) = render_at(&nu_entry(ItemStatus::Done, Some(1_200), None), 0)?;
    let (quiet, _) = render_at(&nu_entry(ItemStatus::Done, None, None), 0)?;

    // -- Check: the running row reads the bound it was given, and no clock.
    // The hourglass is a wide glyph: the buffer holds its second cell as an
    // empty symbol, so the row's cells read the hourglass and `30s` apart.
    let running_line = row_text(&running, 0);
    assert!(
        running_line.contains("nu · \u{231b}") && running_line.contains("30s"),
        "the running rail reads its bound: {running_line:?}"
    );
    assert!(
        !running_line.contains('⏱'),
        "the running rail carries no timer: {running_line:?}"
    );
    assert!(
        !running_line.contains('/'),
        "the running rail carries no live counter: {running_line:?}"
    );

    // -- Check: the settle adds the call's own time behind the bullet.
    let settled_line = row_text(&settled, 0);
    assert!(
        settled_line.contains("nu · ⏱ 1.2s"),
        "the settled rail reads its measure: {settled_line:?}"
    );
    assert!(
        !settled_line.contains("30s"),
        "the settled rail carries no bound: {settled_line:?}"
    );

    // -- Check: a call with neither reads the name alone.
    let quiet_line = row_text(&quiet, 0);
    assert_eq!(
        quiet_line.trim_end(),
        "  ⚙ ✓ nu",
        "a rail with no measure and no bound is the name alone: {quiet_line:?}"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Code surface
// ---------------------------------------------------------------------------

/// WHEN the tool widget renders a code preview, THE call line SHALL open the
/// entry untinted and the surface band SHALL sit below it, closing with its own
/// top and bottom margin rows.
#[test]
fn test_widgets_tool_code_preview_paints_surface_with_margins() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool_entry(
        Some(code_display("nu", "ls | select name")),
        None,
        ItemStatus::Done,
    );
    let theme = test_theme();

    // -- Exec
    let (backend, rows) = render_at(&entry, 0)?;

    // -- Check: the call rows, then the band's margins around the code row.
    assert_eq!(rows, 5, "call rows + two margins + one code row");
    assert!(
        is_untinted(cell_bg(&backend, 0, 0)),
        "the call line is untinted"
    );
    for y in [2u16, 3, 4] {
        assert_eq!(
            cell_bg(&backend, 0, y),
            Some(terminal(theme.code_surface)),
            "row {y} paints the code surface"
        );
        assert_eq!(
            cell_bg(&backend, WIDTH - 1, y),
            Some(terminal(theme.code_surface)),
            "row {y} paints the surface to the pane edge"
        );
    }
    assert!(
        row_text(&backend, 3).contains("ls | select name"),
        "the code body renders: {:?}",
        row_text(&backend, 3)
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Diff surface
// ---------------------------------------------------------------------------

/// WHEN the tool widget renders a diff preview, THE added and removed rows
/// SHALL paint their diff tints over the code surface, and the numbers SHALL
/// keep their gutter.
#[test]
fn test_widgets_tool_diff_preview_paints_line_tints() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool_entry(
        Some(diff_display("@@ -1 +1 @@\n-old\n+new\n")),
        None,
        ItemStatus::Done,
    );
    let theme = test_theme();

    // -- Exec
    let (backend, rows) = render_at(&entry, 0)?;

    // -- Check: call rows, top margin, hunk, removed, added, bottom margin.
    assert_eq!(rows, 7, "call rows + two margins + three diff rows");
    assert!(
        is_untinted(cell_bg(&backend, 0, 0)),
        "the call line stays untinted"
    );
    assert_eq!(cell_bg(&backend, 0, 3), Some(terminal(theme.code_surface)));
    assert_eq!(
        cell_bg(&backend, 0, 4),
        Some(terminal(theme.diff_remove_bg))
    );
    assert_eq!(cell_bg(&backend, 0, 5), Some(terminal(theme.diff_add_bg)));
    assert_eq!(cell_bg(&backend, 0, 6), Some(terminal(theme.code_surface)));
    assert_eq!(
        cell_bg(&backend, WIDTH - 1, 5),
        Some(terminal(theme.diff_add_bg)),
        "the tint covers the whole row"
    );
    assert!(
        row_text(&backend, 4).contains("│old"),
        "the removed row keeps its line-number gutter: {:?}",
        row_text(&backend, 4)
    );
    assert!(
        row_text(&backend, 5).contains("│new"),
        "the added row keeps its line-number gutter: {:?}",
        row_text(&backend, 5)
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// The completed edit keeps the gate preview's band
// ---------------------------------------------------------------------------

/// WHEN one live edit is asked at the gate and then accepted, THE completed
/// entry SHALL paint its diff rows with the backgrounds the gate preview
/// painted: the file-header and hunk rows keep the code surface, and the
/// changed rows keep their tints. The band is the body's content, not the
/// entry's slot.
#[test]
fn test_widgets_tool_completed_edit_keeps_the_gate_preview_backgrounds() -> Result<()> {
    // -- Setup & Fixtures: one live call, asked at the gate with the diff the
    // producer computed.
    let mut state = AppState::default();
    fold_record(&mut state, tool_started(edit_call()));
    fold_record(&mut state, SessionRecord::Permission(edit_gate(EDIT_DIFF)));

    // -- Exec: capture the gate preview's rows, then fold the completion with
    // the edit handler's own payload and capture the completed rows.
    let preview_entry = only_entry(&state)?.clone();
    let (preview, preview_rows) = render_at(&preview_entry, 0)?;
    fold_record(
        &mut state,
        tool_completed(edit_call(), edit_outcome(EDIT_DIFF)),
    );
    let (completed, completed_rows) = render_at(only_entry(&state)?, 0)?;

    // -- Check: the headers and the hunk carry the code surface in both
    // captures; the changed rows carry their tints in both.
    let preview_backgrounds = edit_capture_backgrounds(&preview, preview_rows)?;
    let completed_backgrounds = edit_capture_backgrounds(&completed, completed_rows)?;
    assert_eq!(
        completed_backgrounds, preview_backgrounds,
        "the completed edit paints the gate preview's backgrounds row for row"
    );
    let expected: Vec<_> = edit_row_backgrounds()
        .iter()
        .map(|(_, background)| *background)
        .collect();
    assert_eq!(preview_backgrounds, expected, "the preview band");
    assert_eq!(completed_backgrounds, expected, "the completed band");

    // -- Check: the completion's own stats row rides the same band.
    assert_eq!(
        row_background(&completed, completed_rows, "files=1")?,
        Some(terminal(test_theme().code_surface)),
        "the stats row sits on the code surface"
    );
    Ok(())
}

/// WHEN a resumed session's edit row is rehydrated from the persisted pair, THE
/// replayed row SHALL paint the backgrounds the live completion painted: the
/// band derives from the body's content, so the replay lane inherits it.
#[test]
fn test_widgets_tool_rehydrated_edit_paints_the_live_backgrounds() -> Result<()> {
    // -- Setup & Fixtures: the live lane, asked at the gate and completed.
    let mut state = AppState::default();
    fold_record(&mut state, tool_started(edit_call()));
    fold_record(&mut state, SessionRecord::Permission(edit_gate(EDIT_DIFF)));
    fold_record(
        &mut state,
        tool_completed(edit_call(), edit_outcome(EDIT_DIFF)),
    );
    let (live, live_rows) = render_at(only_entry(&state)?, 0)?;

    // -- Exec: the persisted pair — the call's arguments and the handler's own
    // result text — rehydrated through the replay fold.
    let records = reload_log([
        reloaded_tool(
            "edit",
            &edit_call().arguments,
            ToolOutcome::Success {
                text: edit_result_text(EDIT_DIFF),
            },
        ),
        reloaded_turn_end(),
    ]);
    let mut coordinator = RuntimeCoordinator::new(120, HEIGHT, Some(true));
    coordinator.hydrate_transcript_from_records(records);
    let (replayed, replayed_rows) = render_at(only_entry(coordinator.state())?, 0)?;

    // -- Check: the replayed row paints the live capture's backgrounds row for
    // row, and both carry the expectation table's band.
    let live_backgrounds = edit_capture_backgrounds(&live, live_rows)?;
    let replayed_backgrounds = edit_capture_backgrounds(&replayed, replayed_rows)?;
    assert_eq!(
        replayed_backgrounds, live_backgrounds,
        "the rehydrated edit paints the live completion's backgrounds row for row"
    );
    let expected: Vec<_> = edit_row_backgrounds()
        .iter()
        .map(|(_, background)| *background)
        .collect();
    assert_eq!(replayed_backgrounds, expected, "the rehydrated band");
    Ok(())
}

// ---------------------------------------------------------------------------
// Display selection and plain bodies
// ---------------------------------------------------------------------------

/// WHEN the entry carries both a gate preview and a completion result, THE
/// widget SHALL render the result alone — the result takes over the entry's
/// unified display slot — on the code surface its own content names.
#[test]
fn test_widgets_tool_result_takes_over_the_unified_display_slot() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool_entry(
        Some(plain_display("gate preview")),
        Some(code_display("nu", "result body")),
        ItemStatus::Done,
    );
    let theme = test_theme();

    // -- Exec
    let (backend, rows) = render_at(&entry, 0)?;

    // -- Check: the result body renders; the preview is gone.
    let text: String = (0..rows as u16).map(|y| row_text(&backend, y)).collect();
    assert!(text.contains("result body"), "the result renders");
    assert!(
        !text.contains("gate preview"),
        "the result takes over: the preview must not render beside it"
    );

    // -- Check: the completion body is a code body, so it keeps the band.
    assert_eq!(rows, 5, "call rows + two margins + one body row");
    assert!(
        is_untinted(cell_bg(&backend, 0, 0)),
        "the call line stays untinted"
    );
    for y in 2..u16::try_from(rows)? {
        assert_eq!(
            cell_bg(&backend, 0, y),
            Some(terminal(theme.code_surface)),
            "row {y} paints the code surface"
        );
    }
    Ok(())
}

/// WHEN a completion display carries a diff, THE diff rows SHALL keep their
/// tints over the code surface: the band is the body's content, so the
/// completion paints exactly what the gate preview painted.
#[test]
fn test_widgets_tool_completion_diff_keeps_the_band() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool_entry(
        None,
        Some(diff_display("@@ -1 +1 @@\n-old\n+new\n")),
        ItemStatus::Done,
    );
    let theme = test_theme();

    // -- Exec
    let (backend, rows) = render_at(&entry, 0)?;

    // -- Check: call rows, top margin, hunk, removed, added, bottom margin.
    assert_eq!(rows, 7, "call rows + two margins + three diff rows");
    assert!(is_untinted(cell_bg(&backend, 0, 0)));
    assert_eq!(
        cell_bg(&backend, 0, 2),
        Some(terminal(theme.code_surface)),
        "the top margin paints the code surface"
    );
    assert_eq!(
        cell_bg(&backend, 0, 3),
        Some(terminal(theme.code_surface)),
        "the hunk row sits on the code surface"
    );
    assert_eq!(
        cell_bg(&backend, 0, 4),
        Some(terminal(theme.diff_remove_bg)),
        "the removed row keeps its tint"
    );
    assert_eq!(
        cell_bg(&backend, 0, 5),
        Some(terminal(theme.diff_add_bg)),
        "the added row keeps its tint"
    );
    assert_eq!(
        cell_bg(&backend, 0, 6),
        Some(terminal(theme.code_surface)),
        "the bottom margin closes the band"
    );
    Ok(())
}

/// WHEN the display carries no code or diff content, THE body rows SHALL stay
/// untinted and keep the continuation gutter.
#[test]
fn test_widgets_tool_plain_display_has_no_surface() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool_entry(
        Some(plain_display("no surface here")),
        None,
        ItemStatus::Done,
    );
    let theme = test_theme();

    // -- Exec
    let (backend, rows) = render_at(&entry, 0)?;

    // -- Check
    assert_eq!(rows, 3, "call rows + one plain row");
    assert!(is_untinted(cell_bg(&backend, 0, 2)));
    assert!(row_text(&backend, 2).starts_with("    no surface here"));
    assert_eq!(cell_fg(&backend, 4, 2), Some(terminal(theme.text)));
    Ok(())
}

/// WHEN a plain display carries stats, THE stats row SHALL render muted above
/// the body.
#[test]
fn test_widgets_tool_plain_display_renders_stats_row() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool_entry(Some(stat_display()), None, ItemStatus::Done);
    let theme = test_theme();

    // -- Exec
    let (backend, rows) = render_at(&entry, 0)?;

    // -- Check: call rows, stats row, body row.
    assert_eq!(rows, 4);
    assert!(row_text(&backend, 2).contains("files=1 +2 -0"));
    assert_eq!(cell_fg(&backend, 4, 2), Some(terminal(theme.muted)));
    assert!(row_text(&backend, 3).contains("body"));
    Ok(())
}

// ---------------------------------------------------------------------------
// Verbatim surface
// ---------------------------------------------------------------------------

/// WHEN the tool widget renders a verbatim display, THE body SHALL band like a
/// code block and SHALL keep one row per source line: the producer's own text
/// arrives preformatted, so the drawer recolours and reflows nothing.
#[test]
fn test_widgets_tool_verbatim_preview_bands_one_row_per_line() -> Result<()> {
    // -- Setup & Fixtures
    let entry = tool_entry(
        Some(verbatim_display("graph TD\nnodes: a, b\nedges:\n  a --> b")),
        None,
        ItemStatus::Done,
    );
    let theme = test_theme();

    // -- Exec
    let (backend, rows) = render_at(&entry, 0)?;

    // -- Check: the call rows, the band's two margins, then one row per line.
    assert_eq!(rows, 8, "call rows + two margins + four verbatim rows");
    assert!(
        is_untinted(cell_bg(&backend, 0, 0)),
        "the call line stays untinted"
    );
    for y in 2u16..8 {
        assert_eq!(
            cell_bg(&backend, 0, y),
            Some(terminal(theme.code_surface)),
            "row {y} paints the code surface"
        );
        assert_eq!(
            cell_bg(&backend, WIDTH - 1, y),
            Some(terminal(theme.code_surface)),
            "row {y} bands to the pane edge"
        );
    }
    let body: Vec<String> = (3u16..7).map(|y| row_text(&backend, y)).collect();
    for (row, line) in body
        .iter()
        .zip(["graph TD", "nodes: a, b", "edges:", "  a --> b"])
    {
        assert!(
            row.contains(line),
            "the body keeps the producer's own line: {row:?}"
        );
    }
    assert_eq!(
        cell_fg(&backend, 4, 3),
        Some(terminal(theme.text)),
        "verbatim rows carry no syntax highlight"
    );
    Ok(())
}
