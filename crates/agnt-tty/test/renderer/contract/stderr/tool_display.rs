//! Tool display rows: the completion card through the shared `Display`
//! projection and the shared ANSI painter.

use super::*;

use agnt_kernel::ToolStatus;
use agnt_render::TranscriptBackend;
use agnt_render::tool_view::ToolView;
use agnt_render::transcript::entry::{ToolEntry, TranscriptEntry};
use agnt_render::transcript::ir::DisplayStats;
use agnt_render::transcript::renderer::ItemStatus;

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

    // -- Check: every projected row carries the tool lane's body gutter.
    let rows = written(&bytes);
    for row in [
        "    files=1 +1 -1",
        "    --- a/t.rs",
        "    +++ b/t.rs",
        "    @@ -1,2 +1,2 @@",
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
/// output of the shared `DisplayStats::stats_row`, not a local sentence.
#[test]
fn tool_completion_prints_the_shared_stats_line() -> TestResult {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let call = edit_call();
    let recorded = concat!(
        r#"{"path":"t.rs","diff":"+x\n","stats":"#,
        r#"{"files_changed":2,"insertions":7,"deletions":3,"omitted_files":1}}"#
    );
    let expected = DisplayStats {
        files_changed: Some(2),
        insertions: Some(7),
        deletions: Some(3),
        omitted_files: Some(1),
        ..DisplayStats::default()
    }
    .stats_row()
    .ok_or("the stats record renders one row")?;

    // -- Exec
    {
        let mut renderer = build(&mut bytes, false);
        draw(&mut renderer, completed(&call, recorded));
        renderer.flush();
    }

    // -- Check: the stats row is the projection's, under the body gutter.
    let rows = written(&bytes);
    let expected = format!("    {expected}");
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
        hunk.contains("\x1b[1;"),
        "the hunk header keeps its bold: {hunk:?}"
    );
    Ok(())
}

/// WHEN a plugin tool completes, THEN its preformatted body SHALL print row for
/// row on the code surface and SHALL gain no syntax color: verbatim text is not
/// code to highlight nor prose to rewrap.
#[test]
fn plugin_completion_prints_the_verbatim_body_unhighlighted() -> TestResult {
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

    // -- Check: the verbatim body keeps its own rows, under the body gutter.
    let rows = written(&bytes);
    for row in ["    ┌───┐", "    │ a │", "    └───┘"] {
        assert!(
            rows.iter().any(|line| strip_ansi(line) == row),
            "row {row:?} in {rows:?}"
        );
    }
    // -- Check: the body is banded, and every glyph of it wears the body ink:
    // verbatim text is preformatted, never syntax-highlighted.
    let code_surface = format!(
        "48;2;{};{};{}",
        mocha_theme().code_surface.r,
        mocha_theme().code_surface.g,
        mocha_theme().code_surface.b
    );
    let body = format!(
        "38;2;{};{};{}",
        mocha_theme().text.r,
        mocha_theme().text.g,
        mocha_theme().text.b
    );
    for row in rows
        .iter()
        .filter(|line| line.contains('│') && line.contains('\x1b'))
    {
        assert!(
            row.contains(&code_surface),
            "the verbatim row sits on the code surface: {row:?}"
        );
        let foregrounds = foregrounds(row);
        assert!(
            !foregrounds.is_empty() && foregrounds.iter().all(|run| *run == body),
            "verbatim text gains no syntax color: {row:?}"
        );
    }
    Ok(())
}

/// Every foreground run a styled row writes, as the `38;2;R;G;B` run itself.
fn foregrounds(row: &str) -> Vec<String> {
    let mut runs = Vec::new();
    let mut rest = row;
    while let Some(start) = rest.find("38;2;") {
        let after = &rest[start + "38;2;".len()..];
        let channels: Vec<&str> = after.split(';').take(3).collect();
        runs.push(format!("38;2;{}", channels.join(";")));
        rest = after;
    }
    runs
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
        requested_seconds: None,
    });
    let mut bytes = Vec::new();

    // -- Exec
    {
        let mut renderer = build(&mut bytes, true);
        draw(&mut renderer, completed(&call, DIFF));
        renderer.flush();
    }

    // -- Check: the display block is what the record draws first, and the
    // backend's rows between the band's two margin rows are the same block. The
    // backend paints a known width, so its rows carry the cells past their words —
    // the surface's own — where the record path leaves that to the terminal; the
    // words and their ink are the part both share. The margins are the entry's own
    // rows, and the record renderer leaves both to the plan.
    let mut backend = TtyBackend::new(true);
    backend.paint_item(
        &crate::renderer::backend::support::item(&entry, WIDTH, false, 0),
        &mocha_theme(),
    );
    let painted = backend.output();
    let call_count = crate::renderer::backend::support::call_row_count(&entry);
    let margin = painted.get(call_count).ok_or("the band's opening margin")?;
    let surface = format!(
        "48;2;{};{};{}",
        mocha_theme().code_surface.r,
        mocha_theme().code_surface.g,
        mocha_theme().code_surface.b
    );
    assert!(
        margin.contains(&surface),
        "the margin carries the code surface: {margin:?}"
    );
    assert!(
        strip_ansi(margin).trim().is_empty(),
        "the margin is a row of cells, no word on it: {margin:?}"
    );
    let closing = painted.last().ok_or("the band's closing margin")?;
    assert!(
        closing.contains(&surface),
        "the closing margin carries the code surface: {closing:?}"
    );
    assert!(
        strip_ansi(closing).trim().is_empty(),
        "the closing margin is a row of cells, no word on it: {closing:?}"
    );
    let body = painted
        .get(call_count + 1..painted.len().saturating_sub(1))
        .ok_or("the call row, the margins and the body")?;
    let drawn = written(&bytes);
    let block = drawn.get(..body.len()).ok_or("the record draws the body")?;
    for (drawn_row, backend_row) in block.iter().zip(body) {
        assert!(
            backend_row.starts_with(drawn_row.as_str()),
            "the record's row opens the backend's: {drawn_row:?} in {backend_row:?}"
        );
        let tail = strip_ansi(&backend_row[drawn_row.len()..]);
        assert!(
            tail.chars().all(|ch| ch == ' '),
            "the backend adds cells past the words, never words: {backend_row:?}"
        );
    }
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

    // -- Check: the start rows are the shared call projection under the family
    // decoration — the name and the arrowed payload — and no preview block
    // follows them.
    let rows = written(&bytes);
    assert_eq!(rows.len(), 2, "the start rows alone: {rows:?}");
    let row = rows.first().ok_or("the start row")?;
    assert!(
        row.starts_with("  ⚙ ") && row.contains("edit"),
        "got {row:?}"
    );
    let payload = rows.get(1).ok_or("the payload row")?;
    assert_eq!(payload, "    → t.rs (diff)");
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
