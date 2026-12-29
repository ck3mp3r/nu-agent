//! The pending preview row: the card a call's arguments form, computed on demand
//! by the runtime and drawn through the shared display projection.
//!
//! The record carries the call and nothing else — no preview field, no stored
//! card — so the surface asks the runtime for the card while the call is pending,
//! exactly as the TUI's gate path asks it at decision time.

use super::*;

use agnt_render::TranscriptBackend;
use agnt_render::tool_view::ToolView;
use agnt_render::transcript::entry::{ToolEntry, TranscriptEntry};
use agnt_render::transcript::renderer::ItemStatus;

use crate::renderer::backend::TtyBackend;

/// The row width the entry-model backend renders these fixtures at. Every row of
/// every fixture is shorter than this, so the two surfaces agree without the
/// record path having to choose a wrap width of its own.
const WIDTH: usize = 40;

/// WHEN a pending call's arguments form a card, THEN the renderer draws the call
/// line and the card's projected rows beneath it.
#[test]
fn pending_preview_draws_the_projected_rows_after_the_call_line() -> TestResult {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let call = nu_call(r#"{"command":"ls | sort"}"#);

    // -- Exec
    {
        let mut renderer = build(&mut bytes, false).with_cwd("/tmp");
        draw(&mut renderer, started(&call));
        renderer.flush();
    }

    // -- Check: the call line first, then the command the card carries.
    let rows = written(&bytes);
    let row = rows.first().ok_or("the call line")?;
    assert!(
        row.starts_with("  ⚙ ") && row.contains("nu"),
        "the call line comes first: {row:?}"
    );
    assert!(
        rows.iter().skip(1).any(|line| line.contains("ls | sort")),
        "the card rows follow: {rows:?}"
    );
    Ok(())
}

/// WHEN the same pending call is drawn by the record renderer and rendered by
/// `TtyBackend` as an entry, THEN the card rows are identical: one derivation,
/// one projection.
#[test]
fn pending_preview_rows_match_the_tty_backend() -> TestResult {
    // -- Setup & Fixtures: the display the drawer derives from the same call and
    // the same producer content.
    let call = nu_call(r#"{"command":"ls | sort"}"#);
    let display = call
        .preview_body(Some("ls | sort"))
        .ok_or("a nu call draws its card")?;
    let entry = TranscriptEntry::Tool(ToolEntry {
        call: call.clone(),
        preview: Some(display),
        result: None,
        status: ItemStatus::InProgress,
        elapsed_millis: None,
        requested_seconds: None,
    });
    let mut bytes = Vec::new();

    // -- Exec
    {
        let mut renderer = build(&mut bytes, false).with_cwd("/tmp");
        draw(&mut renderer, started(&call));
        renderer.flush();
    }

    // -- Check: the backend's rows after its decorated call row are the block the
    // record renderer draws after its own call row. The band's two margin rows come
    // at its ends: they are the entry's own rows — the record renderer leaves both
    // to the plan — so the projection it prints starts one row below the opening
    // margin and ends one row above the closing one.
    let mut backend = TtyBackend::new(false);
    backend.paint_item(
        &crate::renderer::backend::support::item(&entry, WIDTH, false, 0),
        &mocha_theme(),
    );
    let painted = backend.output();
    let margin = painted.get(1).ok_or("the band's opening margin")?;
    assert!(margin.is_empty(), "the margin is a blank row: {margin:?}");
    let closing = painted.last().ok_or("the band's closing margin")?;
    assert!(
        closing.is_empty(),
        "the band closes on a blank row: {closing:?}"
    );
    let body = painted
        .get(2..painted.len().saturating_sub(1))
        .ok_or("the call row, the margins and the card")?;
    let drawn = written(&bytes);
    let block = drawn.get(1..).ok_or("the record draws the card")?;
    assert_eq!(block, body);
    Ok(())
}

/// WHEN the surface holds no session cwd, THEN the pending call draws its call
/// line only: the card is never computed without a base to resolve against.
#[test]
fn pending_preview_without_a_cwd_draws_the_call_line_only() -> TestResult {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let call = nu_call(r#"{"command":"ls | sort"}"#);

    // -- Exec
    {
        let mut renderer = build(&mut bytes, false);
        draw(&mut renderer, started(&call));
        renderer.flush();
    }

    // -- Check
    let rows = written(&bytes);
    assert_eq!(rows.len(), 1, "the call line alone: {rows:?}");
    Ok(())
}

/// WHEN the content gate is closed, THEN no pending card row prints: the card
/// rides the same gate as the result body.
#[test]
fn pending_preview_is_gated_with_the_result_body() -> TestResult {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();
    let call = nu_call(r#"{"command":"ls | sort"}"#);

    // -- Exec
    {
        let mut renderer = build_with_bodies(&mut bytes, false).with_cwd("/tmp");
        draw(&mut renderer, started(&call));
        renderer.flush();
    }

    // -- Check
    let rows = written(&bytes);
    assert_eq!(rows.len(), 1, "the gated card prints nothing: {rows:?}");
    assert!(
        !rows.iter().any(|line| line.contains("ls | sort")),
        "no card row behind the gate: {rows:?}"
    );
    Ok(())
}

/// WHEN the operator passed `-q`, THEN no pending card is drawn either: the same
/// gate closes on quiet, so the card is never computed for a surface that hides
/// it.
#[test]
fn pending_preview_is_silenced_by_quiet() -> TestResult {
    // -- Setup & Fixtures: the content gate stays open, so only the quiet override
    // closes the policy.
    let mut bytes = Vec::new();
    let call = nu_call(r#"{"command":"ls | sort"}"#);

    // -- Exec
    {
        let mut renderer = build_quiet(&mut bytes).with_cwd("/tmp");
        draw(&mut renderer, started(&call));
        renderer.flush();
    }

    // -- Check
    let rows = written(&bytes);
    assert!(rows.is_empty(), "quiet draws nothing: {rows:?}");
    Ok(())
}

/// WHEN a pending `edit` names a path relative to the session cwd, THEN the card
/// is planned against that directory; a cwd the path cannot resolve in draws no
/// card.
#[test]
fn pending_edit_card_resolves_against_the_session_cwd() -> TestResult {
    // -- Setup & Fixtures: a directory of this test's own, so the relative path
    // has exactly one place it can resolve in.
    let base = std::env::temp_dir().join(format!("agnt-tty-preview-{}", std::process::id()));
    std::fs::create_dir_all(&base)?;
    let call = edit_call(r#"{"path":"new.txt","operation":{"type":"create","content":"hello\n"}}"#);
    let mut resolved = Vec::new();
    let mut unresolved = Vec::new();

    // -- Exec
    {
        let mut renderer = build(&mut resolved, false).with_cwd(&base);
        draw(&mut renderer, started(&call));
        renderer.flush();
    }
    {
        let mut renderer = build(&mut unresolved, false).with_cwd("/nonexistent-cwd");
        draw(&mut renderer, started(&call));
        renderer.flush();
    }

    // -- Check: the plan is drawn, and the same call in a directory it cannot
    // resolve in draws the call line alone.
    let rows = written(&resolved);
    assert!(
        rows.iter().any(|line| line.ends_with("│hello")),
        "the card plans the create: {rows:?}"
    );
    assert_eq!(
        written(&unresolved),
        [
            format!("  ⚙ {} edit", ItemStatus::InProgress.indicator_char(0)),
            "    → new.txt (diff)".to_string()
        ],
        "an unresolvable path draws the call rows alone"
    );
    std::fs::remove_dir_all(&base)?;
    Ok(())
}

/// WHEN the interactive surface draws the card, THEN the running glyph gives the
/// line up for the whole block: the card starts on a row of its own instead of
/// being written over the live row.
#[test]
fn pending_preview_takes_the_line_from_the_running_glyph() -> TestResult {
    // -- Setup & Fixtures: a tty renderer, so the spinner owns a line.
    let mut bytes = Vec::new();
    let call = nu_call(r#"{"command":"ls | sort"}"#);

    // -- Exec
    {
        let mut renderer = build(&mut bytes, true).with_cwd("/tmp");
        draw(&mut renderer, started(&call));
        renderer.flush();
    }

    // -- Check: the card is drawn, and no row carries both the live call row and
    // the card — a carriage return separates them, so the card owns its lines.
    // The code row is highlighted in place, so its tokens are matched one by one.
    let out = String::from_utf8_lossy(&bytes).replace('\r', "\n");
    assert!(
        out.contains("sort"),
        "the card is drawn under the running glyph: {out:?}"
    );
    for row in out.lines() {
        assert!(
            !(row.contains("⏱") && row.contains("sort")),
            "the card must not be written over the live row: {row:?}"
        );
    }
    Ok(())
}

/// WHEN the arguments form no card, THEN the pending call draws its call rows
/// only: a builtin with no card, an unparseable argument string, and an `edit`
/// with no plan all answer the same.
#[test]
fn pending_call_without_a_card_draws_the_call_rows_only() -> TestResult {
    // -- Setup & Fixtures
    let cases = [
        ("read", r#"{"path":"t.rs"}"#, "t.rs"),
        ("edit", r#"{"path":"t.rs"}"#, "t.rs (diff)"),
        ("edit", "{not json", "{not json"),
        ("mcp__list_prs", r#"{"path":"t.rs"}"#, r#"{"path":"t.rs"}"#),
    ];

    // -- Exec & Check
    for (name, arguments, payload) in cases {
        let mut bytes = Vec::new();
        {
            let mut renderer = build(&mut bytes, false).with_cwd("/tmp");
            draw(
                &mut renderer,
                started(&ToolCall::new(
                    name,
                    agnt_runtime::tools::handler::ToolSource::Builtin,
                    arguments,
                )),
            );
            renderer.flush();
        }
        let rows = written(&bytes);
        assert_eq!(
            rows,
            [
                format!("  ⚙ {} {name}", ItemStatus::InProgress.indicator_char(0)),
                format!("    → {payload}")
            ],
            "case '{name}': the call rows alone"
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Test Support
// ---------------------------------------------------------------------------

type TestResult = core::result::Result<(), Box<dyn std::error::Error>>;

/// A plain renderer over `bytes`, its content gate open.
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

/// The same renderer with the content gate set by the caller.
fn build_with_bodies(bytes: &mut Vec<u8>, bodies: bool) -> StderrUiRenderer<&mut Vec<u8>> {
    StderrUiRenderer::new(
        bytes,
        UiPolicy {
            quiet: false,
            verbosity: Verbosity::Normal,
            tier: tier_of(bodies),
        },
        false,
        mocha_theme(),
    )
}

/// The same renderer under the operator's `-q`, with the content gate open.
fn build_quiet(bytes: &mut Vec<u8>) -> StderrUiRenderer<&mut Vec<u8>> {
    StderrUiRenderer::new(
        bytes,
        UiPolicy {
            quiet: true,
            verbosity: Verbosity::Quiet,
            tier: ContentTier::Bodies,
        },
        false,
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

fn nu_call(arguments: &str) -> ToolCall {
    ToolCall::new(
        "nu",
        agnt_runtime::tools::handler::ToolSource::Builtin,
        arguments,
    )
}

fn edit_call(arguments: &str) -> ToolCall {
    ToolCall::new(
        "edit",
        agnt_runtime::tools::handler::ToolSource::Builtin,
        arguments,
    )
}

/// The start record for `call`: the kernel record is unchanged, so it carries the
/// call and nothing else.
fn started(call: &ToolCall) -> SessionRecord {
    SessionRecord::Tool(ToolRecord::Started { call: call.clone() })
}
