//! Tool display rows: the completion card through the shared `Display`
//! projection and the shared ANSI painter.

use super::*;

use agnt_kernel::ToolStatus;
use agnt_render::tool_view::ToolView;
use agnt_render::transcript::entry::{ToolEntry, TranscriptEntry};
use agnt_render::transcript::ir::{DisplayStats, format_stats_line};
use agnt_render::transcript::renderer::ItemStatus;
use agnt_render::{RenderBackend, RowRect};

use crate::renderer::backend::TtyBackend;

/// The row width the entry-model backend renders these fixtures at. Every row
/// of every fixture is shorter than this, so the two surfaces agree without the
/// record path having to choose a wrap width of its own.
const WIDTH: usize = 40;

/// One diff the `edit` handler reports: a hunk with a context, a removed and an
/// added row, every row short enough to stay on one terminal row.
const DIFF: &str = "\
--- a/t.rs
+++ b/t.rs
@@ -1,2 +1,2 @@
 ctx
-old
+new";

/// WHEN an `edit` completes, THEN the renderer prints the projected display
/// rows: the shared stats line, the file headers, the hunk header, and the
/// gutter rows a bare line scan cannot build.
#[test]
fn tool_completion_prints_the_projected_diff_rows() -> TestResult {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let call = edit_call();

    // -- Exec
    {
        let mut renderer = build(&mut bytes, false);
        draw(&mut renderer, completed(&call, DIFF));
        renderer.flush();
    }

    // -- Check
    let rows = written(&bytes);
    for row in [
        "files=1 +1 -1",
        "--- a/t.rs",
        "+++ b/t.rs",
        "@@ -1,2 +1,2 @@",
    ] {
        assert!(
            rows.iter().any(|line| line == row),
            "row {row:?} in {rows:?}"
        );
    }
    for body in ["│ctx", "│old", "│new"] {
        assert!(
            rows.iter().any(|line| line.ends_with(body)),
            "body row {body:?} in {rows:?}"
        );
    }
    Ok(())
}

/// WHEN a display section carries stats, THEN the printed row is the exact
/// output of the shared `format_stats_line`, not a local sentence.
#[test]
fn tool_completion_prints_the_shared_stats_line() -> TestResult {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let call = edit_call();
    let recorded = concat!(
        r#"{"path":"t.rs","diff":"+x\n","stats":"#,
        r#"{"files_changed":2,"insertions":7,"deletions":3,"omitted_files":1}}"#
    );
    let expected = format_stats_line(&DisplayStats {
        files_changed: Some(2),
        insertions: Some(7),
        deletions: Some(3),
        omitted_files: Some(1),
        ..DisplayStats::default()
    })
    .ok_or("the stats record renders one row")?;

    // -- Exec
    {
        let mut renderer = build(&mut bytes, false);
        draw(&mut renderer, completed(&call, recorded));
        renderer.flush();
    }

    // -- Check
    let rows = written(&bytes);
    assert!(
        rows.iter().any(|line| line == &expected),
        "row {expected:?} in {rows:?}"
    );
    assert!(
        !rows.iter().any(|line| line.contains("files changed")),
        "no local stats sentence in {rows:?}"
    );
    Ok(())
}

/// WHEN the terminal has no color, THEN the same rows print with no escape at
/// all.
#[test]
fn tool_completion_without_color_prints_no_escapes() -> TestResult {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();

    // -- Exec
    {
        let mut renderer = build(&mut bytes, false);
        draw(&mut renderer, completed(&edit_call(), DIFF));
        renderer.flush();
    }

    // -- Check
    let rows = written(&bytes);
    assert!(!rows.is_empty(), "the completion draws rows");
    for row in &rows {
        assert!(!row.contains('\x1b'), "no escapes in {row:?}");
    }
    Ok(())
}

/// WHEN color is on, THEN every hint styles per the theme: the gutter is muted,
/// the hunk header is bold, and the added and removed rows carry their bands. A
/// line-wide `Normal` style paints none of these.
#[test]
fn tool_completion_styles_every_row_by_its_hint() -> TestResult {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();

    // -- Exec
    {
        let mut renderer = build(&mut bytes, true);
        draw(&mut renderer, completed(&edit_call(), DIFF));
        renderer.flush();
    }

    // -- Check: only the projected rows are painted, so a row that carries an
    // escape and the span's text is the display row, not the raw echo below it.
    let rows = written(&bytes);
    let painted = |needle: &str| {
        rows.iter()
            .find(|line| line.contains(needle) && line.contains('\x1b'))
            .cloned()
    };
    let context = painted("ctx").ok_or("the context row renders painted")?;
    let added = painted("new").ok_or("the added row renders painted")?;
    let removed = painted("old").ok_or("the removed row renders painted")?;
    let hunk = painted("@@ -1,2 +1,2 @@").ok_or("the hunk row renders painted")?;
    assert!(
        context.contains("38;2;"),
        "the gutter keeps its muted foreground: {context:?}"
    );
    assert!(
        removed.contains("48;2;") && added.contains("48;2;"),
        "the body rows carry their band: {removed:?} / {added:?}"
    );
    assert!(
        hunk.contains("\x1b[1m"),
        "the hunk header keeps its bold: {hunk:?}"
    );
    Ok(())
}

/// WHEN a plugin tool completes, THEN its preformatted body prints row for row
/// and unstyled: verbatim text is not code to highlight nor prose to rewrap.
#[test]
fn plugin_completion_prints_the_verbatim_body_unstyled() -> TestResult {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let call = ToolCall::new(
        "render_mermaid",
        agnt_runtime::tools::handler::ToolSource::Closure,
        "{}",
    );
    let recorded = r#"{"result":"ok","display":"┌───┐\n│ a │\n└───┘"}"#;

    // -- Exec
    {
        let mut renderer = build(&mut bytes, true);
        draw(&mut renderer, completed(&call, recorded));
        renderer.flush();
    }

    // -- Check
    let rows = written(&bytes);
    for row in ["┌───┐", "│ a │", "└───┘"] {
        assert!(
            rows.iter().any(|line| line == row),
            "row {row:?} in {rows:?}"
        );
    }
    Ok(())
}

/// WHEN the record renderer draws the same completion as `TtyBackend` draws its
/// entry, THEN the display rows are identical: one projection, one painter.
#[test]
fn tool_completion_rows_match_the_tty_backend() -> TestResult {
    // -- Setup & Fixtures
    let call = edit_call();
    let display = call
        .result_body(Some(DIFF), ToolStatus::Success)
        .ok_or("an edit body")?;
    let entry = TranscriptEntry::Tool(ToolEntry {
        call: call.clone(),
        preview: None,
        result: Some(display),
        status: ItemStatus::Done,
        elapsed_millis: None,
    });
    let mut bytes = Vec::new();

    // -- Exec
    {
        let mut renderer = build(&mut bytes, true);
        draw(&mut renderer, completed(&call, DIFF));
        renderer.flush();
    }

    // -- Check: the display block is what the record draws first, and the
    // backend's rows after the decorated call row are the same block.
    let mut backend = TtyBackend::new(true);
    let rows = backend.measure(&entry, WIDTH);
    backend.render(&entry, RowRect::new(0, WIDTH, rows), &mocha_theme());
    let body = backend
        .output()
        .get(1..)
        .ok_or("the call row and the body")?;
    let drawn = written(&bytes);
    let block = drawn.get(..body.len()).ok_or("the record draws the body")?;
    assert_eq!(block, body);
    Ok(())
}

/// WHEN a call merely starts, THEN the renderer draws no preview block: the
/// started record carries the call only, and no preview display is derivable
/// from it. The one row is the start line the mode already draws.
#[test]
fn pending_call_draws_no_preview_row() -> TestResult {
    // -- Setup & Fixtures: no tty, so no spinner and no color; the start line is
    // the only row this record produces.
    let mut bytes = Vec::new();
    let call = edit_call();

    // -- Exec
    {
        let mut renderer = build(&mut bytes, false);
        draw(
            &mut renderer,
            SessionRecord::Tool(ToolRecord::Started { call }),
        );
        renderer.flush();
    }

    // -- Check: the start row is the shared call projection under the family
    // decoration, and no preview block follows it.
    let rows = written(&bytes);
    assert_eq!(rows.len(), 1, "the start line alone: {rows:?}");
    let row = rows.first().ok_or("the start row")?;
    assert!(
        row.starts_with("[tool] ") && row.contains("edit → t.rs (diff)"),
        "got {row:?}"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Test Support
// ---------------------------------------------------------------------------

type TestResult = core::result::Result<(), Box<dyn std::error::Error>>;

fn build(bytes: &mut Vec<u8>, use_color: bool) -> StderrUiRenderer<&mut Vec<u8>> {
    StderrUiRenderer::new(
        bytes,
        UiPolicy {
            quiet: false,
            verbosity: Verbosity::Normal,
            tier: ContentTier::Bodies,
        },
        use_color,
        mocha_theme(),
    )
}

/// The rows the renderer wrote, in order.
fn written(bytes: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .map(str::to_string)
        .collect()
}

fn edit_call() -> ToolCall {
    ToolCall::new(
        "edit",
        agnt_runtime::tools::handler::ToolSource::Builtin,
        r#"{"path":"t.rs"}"#,
    )
}

/// The completion record for `call` whose result text is `text`.
fn completed(call: &ToolCall, text: &str) -> SessionRecord {
    SessionRecord::Tool(ToolRecord::Completed {
        call: call.clone(),
        outcome: ToolOutcome::Success {
            text: text.to_string(),
        },
        elapsed_millis: Some(5),
    })
}
