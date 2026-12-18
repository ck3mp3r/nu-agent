//! The per-row-kind background matrix: one case per row kind the transcript draws,
//! each pinned to the surface slot the pane paints it on.
//!
//! The surface is a fact of the render-side projection, resolved through the one
//! style arm: `user_surface` on the user family, `code_surface` on a banded block,
//! and the pane's `base` behind every other row — the terminal's own default is
//! never the row's background.

use agnt_kernel::{A2aTaskRecord, SessionRecord};
use agnt_render::transcript::entry::{BannerEntry, ReasoningEntry, TranscriptEntry};
use agnt_render::transcript::ir::{ContentKind, Display, DisplaySection, MessageRole, NoticeKind};
use agnt_render::transcript::manager::TranscriptManager;
use agnt_render::transcript::render::RowContext;
use agnt_render::transcript::renderer::ItemStatus;
use agnt_render::{Color, LayoutPlanner, Theme};
use unicode_width::UnicodeWidthStr;

use crate::renderer::backend::TtyBackend;
use crate::transcript_view::TranscriptFold;

use super::support::*;

// region:    --- Tests

/// WHEN any row kind paints, THEN every one of its rows SHALL carry the surface
/// the pane paints it on — and no surface SHALL bleed onto a family that names
/// none.
#[test]
fn test_renderer_bg_every_row_kind_carries_its_surface() -> Result<()> {
    // -- Setup & Fixtures
    let theme = slots_theme();

    // -- Exec & Check
    for kind in row_kinds(&theme)? {
        let rows = render_themed(&kind.entry, WIDTH, true, &theme);
        let head = rows.first().ok_or("the kind paints at least one row")?;
        assert_rows_carry(kind.name, std::slice::from_ref(head), &[band_of(kind.head)]);
        if rows.len() > 1 {
            assert_rows_carry(kind.name, &rows[1..], &[band_of(kind.body)]);
        }
    }
    Ok(())
}

/// WHEN a user turn paints, THEN its rail SHALL be a cell of the row: the gutter's
/// escape carries the user surface, and the prose sits inside the same range.
#[test]
fn test_renderer_bg_user_rail_is_a_cell_of_the_row() -> Result<()> {
    // -- Setup & Fixtures
    let theme = slots_theme();
    let band = band_of(theme.user_surface);
    let entry = message_entry(
        MessageRole::User,
        "what changed in the render loop, and why did the seam move?",
    );

    // -- Exec
    let rows = render_themed(&entry, WIDTH, true, &theme);

    // -- Check: the rail opens every row of the block, inside the surface's paint.
    assert!(rows.len() > 1, "the turn wraps: {rows:?}");
    for row in &rows {
        let head_escape = row.split('m').next().unwrap_or_default();
        assert!(
            head_escape.contains(&band),
            "the head is a cell of the row: {row:?}"
        );
        assert!(
            strip_ansi(row).starts_with("╎ "),
            "every row of the block keeps the rail: {row:?}"
        );
    }
    Ok(())
}

/// WHEN a user turn is planned, THEN the block's own margin rows SHALL carry the
/// user surface across the paint width: the row belongs to the block, and the
/// manager places bare gaps only.
#[test]
fn test_renderer_bg_user_margin_row_carries_the_user_surface() -> Result<()> {
    // -- Setup & Fixtures
    let theme = slots_theme();
    let width = WIDTH;
    let entries = [
        message_entry(MessageRole::Assistant, "an answer"),
        message_entry(MessageRole::User, "a prompt"),
    ];

    // -- Exec: the plan's own blocks, painted in frame order.
    let rows = render_entries(&entries, width, &theme);
    let plan = frame_plan(&entries, width);
    let block = plan
        .items
        .iter()
        .find(|item| item.entry.is_some() && item.index == 1)
        .ok_or("the user block is planned")?;

    // -- Check: the block's first and last rows are its own margins.
    for offset in [0, block.rect.rows - 1] {
        let margin = rows
            .get(block.rect.row + offset)
            .ok_or("the block's own margin row")?;
        let runs = bg_runs(margin);
        assert!(!runs.is_empty(), "the row paints a surface: {margin:?}");
        assert!(
            runs.iter().all(|run| run == &band_of(theme.user_surface)),
            "the row is a row of the block: {margin:?}"
        );
        assert_eq!(
            strip_ansi(margin),
            format!("╎ {}", " ".repeat(width - 2)),
            "the row is the block's rail and cells: {margin:?}"
        );
    }
    Ok(())
}

/// The rows a whole frame paints at `width`, boundary rows included: the one
/// plan's own blocks, drawn by one backend.
fn render_entries(entries: &[TranscriptEntry], width: usize, theme: &Theme) -> Vec<String> {
    let mut backend = TtyBackend::new(true);
    frame_plan(entries, width).paint(&mut backend, theme);
    backend.into_rows()
}

/// The one plan over `entries`, at `width`.
fn frame_plan(entries: &[TranscriptEntry], width: usize) -> agnt_render::FramePlan {
    let mut manager = TranscriptManager::default();
    for entry in entries {
        manager.append(entry.clone());
    }
    LayoutPlanner::plan(&manager, &RowContext::new(width, false, 0))
}

/// WHEN a peer task reaches a terminal state, THEN its completion row SHALL paint
/// as a user block: its own margins, and the peer row they frame, all on the user
/// lane.
#[test]
fn test_renderer_bg_a2a_completion_row_is_a_user_block() -> Result<()> {
    // -- Setup & Fixtures
    let theme = slots_theme();
    let entry = a2a_entry()?;

    // -- Exec
    let rows = render_themed(&entry, WIDTH, true, &theme);

    // -- Check: the block opens on its own margin, then the peer row.
    assert!(
        strip_ansi(rows.get(1).ok_or("the completion row")?).starts_with("╎ [A2A] "),
        "the peer row is the user lane's: {rows:?}"
    );
    assert_rows_carry(
        "a2a completion rows",
        &rows,
        std::slice::from_ref(&band_of(theme.user_surface)),
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Full-width cells

/// WHEN any row kind paints with colours on, THEN its cells SHALL reach the pane's
/// last column: the lane's head, the text, and the blank run past the text all
/// carry the row's background, so no cell of a row is left to the terminal's own.
#[test]
fn test_renderer_bg_every_row_fills_the_pane_width() -> Result<()> {
    // -- Setup & Fixtures
    let theme = slots_theme();

    // -- Exec & Check
    for kind in row_kinds(&theme)? {
        let rows = render_themed(&kind.entry, WIDTH, true, &theme);
        assert!(!rows.is_empty(), "{} paints rows", kind.name);
        for row in &rows {
            assert_eq!(
                UnicodeWidthStr::width(strip_ansi(row).as_str()),
                WIDTH,
                "{}: the row's cells reach the pane's last column: {row:?}",
                kind.name
            );
            assert!(
                !bg_runs(row).is_empty(),
                "{}: the row paints cells: {row:?}",
                kind.name
            );
        }
    }
    Ok(())
}

/// WHEN a surface's rows paint, THEN the cells past their words SHALL carry the
/// surface that row sits on: the trailing run is painted, never left to the
/// terminal's own.
#[test]
fn test_renderer_bg_trailing_cells_carry_the_row_surface() -> Result<()> {
    // -- Setup & Fixtures
    let theme = slots_theme();

    // -- Exec & Check
    for kind in row_kinds(&theme)? {
        let rows = render_themed(&kind.entry, WIDTH, true, &theme);
        assert!(!rows.is_empty(), "{} paints rows", kind.name);
        for (index, row) in rows.iter().enumerate() {
            let surface = if index == 0 { kind.head } else { kind.body };
            let text = strip_ansi(row);
            assert!(
                text.trim_end().len() < text.len(),
                "{}: the row leaves cells past its words: {row:?}",
                kind.name
            );
            assert_eq!(
                *bg_runs(row).last().ok_or("the trailing run")?,
                band_of(surface),
                "{}: the trailing cells are the row's surface: {row:?}",
                kind.name
            );
        }
    }
    Ok(())
}

// endregion: --- Full-width cells

// region:    --- Test Support

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The width every fixture paints at.
const WIDTH: usize = 40;

/// A theme whose surfaces each carry their own value, so a row's paint names the
/// slot it took rather than a shade two slots happen to share.
fn slots_theme() -> Theme {
    Theme {
        base: rgb(1, 1, 1),
        user_surface: rgb(10, 10, 10),
        code_surface: rgb(20, 20, 20),
        diff_add_bg: rgb(30, 30, 30),
        diff_remove_bg: rgb(31, 31, 31),
        ..Theme::default()
    }
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { r, g, b }
}

/// One row kind under audit: its name, the entry that draws it, and the surface its
/// first row and its body rows take.
struct RowKind {
    name: &'static str,
    entry: TranscriptEntry,
    head: Color,
    body: Color,
}

/// Every row kind the transcript draws.
fn row_kinds(theme: &Theme) -> Result<Vec<RowKind>> {
    let user = theme.user_surface;
    let base = theme.base;
    let code = theme.code_surface;
    Ok(vec![
        RowKind {
            name: "user body rows",
            entry: message_entry(MessageRole::User, "a prompt"),
            head: user,
            body: user,
        },
        RowKind {
            name: "assistant prose",
            entry: message_entry(MessageRole::Assistant, "an answer"),
            head: base,
            body: base,
        },
        RowKind {
            name: "a2a completion rows",
            entry: a2a_entry()?,
            head: user,
            body: user,
        },
        RowKind {
            name: "tool frame rows",
            entry: tool_entry("read", r#"{"path":"a.rs"}"#, None),
            head: base,
            body: base,
        },
        RowKind {
            name: "banded code",
            entry: tool_entry(
                "nu",
                r#"{"command":"ls"}"#,
                Some(code_display("let a = 1;")),
            ),
            head: base,
            body: code,
        },
        RowKind {
            name: "reasoning rail",
            entry: reasoning_entry(),
            head: base,
            body: base,
        },
        RowKind {
            name: "notice rows",
            entry: notice_entry(NoticeKind::System, "the session is recorded"),
            head: base,
            body: base,
        },
        RowKind {
            name: "banner row",
            entry: banner_entry(),
            head: base,
            body: base,
        },
        RowKind {
            name: "task rows",
            entry: task_entry("auto", ItemStatus::Done),
            head: base,
            body: base,
        },
    ])
}

/// The entry a peer task's completion row folds into.
fn a2a_entry() -> Result<TranscriptEntry> {
    let wire = serde_json::json!({
        "task": {
            "id": "task-1",
            "status": { "state": "TASK_STATE_COMPLETED", "timestamp": "2023-11-14T22:13:20.000Z" },
            "artifacts": [],
        },
        "agent_label": "lucy",
    });
    let record: A2aTaskRecord = serde_json::from_value(wire)?;
    let mut fold = TranscriptFold::default();
    fold.fold(&SessionRecord::A2aTask(record));
    fold.manager()
        .entries()
        .cloned()
        .collect::<Vec<_>>()
        .first()
        .cloned()
        .ok_or_else(|| "the completion row folds into one entry".into())
}

fn reasoning_entry() -> TranscriptEntry {
    TranscriptEntry::Reasoning(ReasoningEntry {
        status: ItemStatus::Done,
        thinking: None,
        redacted: false,
        elapsed_millis: Some(1_200),
    })
}

fn banner_entry() -> TranscriptEntry {
    TranscriptEntry::Banner(BannerEntry {
        text: "nu-agent".to_string(),
    })
}

fn code_display(content: &str) -> Display {
    Display {
        title: None,
        sections: vec![DisplaySection {
            label: None,
            kind: ContentKind::Code {
                language: "nu".to_string(),
            },
            content: content.to_string(),
            stats: None,
        }],
    }
}

/// Assert every row of `kind` paints one of `allowed` and nothing else.
fn assert_rows_carry(kind: &str, rows: &[String], allowed: &[String]) {
    assert!(!rows.is_empty(), "{kind} paints rows");
    for row in rows {
        let runs = bg_runs(row);
        assert!(
            !runs.is_empty(),
            "{kind}: every row paints a surface: {row:?}"
        );
        for run in runs {
            assert!(
                allowed.contains(&run),
                "{kind}: row paints {run:?}, one of {allowed:?}: {row:?}"
            );
        }
    }
}

/// Drop ANSI escape sequences: an escape starts at `\x1b` and ends at the first
/// byte in the CSI final-byte range.
fn strip_ansi(text: &str) -> String {
    let mut stripped = String::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            for next in chars.by_ref() {
                if ('@'..='~').contains(&next) && next != '[' {
                    break;
                }
            }
        } else {
            stripped.push(ch);
        }
    }
    stripped
}

// endregion: --- Test Support
