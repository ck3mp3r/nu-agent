//! The margin and gap goldens: the rows a block reserves inside its own rect, and
//! the rows the pane bleeds around it.
//!
//! A banded card's two margins are rows of the entry, and the pad row the planner
//! keeps under the block is the pane's own background. The gap rows between two
//! entries belong to the plan, save the ones that touch a user block: those bleed
//! the block's surface and its rail.

use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::ir::{ContentKind, Display, DisplaySection, MessageRole};
use agnt_render::transcript::manager::TranscriptManager;
use agnt_render::transcript::render::RowContext;
use agnt_render::{Color, LayoutPlanner, Theme};

use crate::renderer::backend::TtyBackend;

use super::support::{band_of, bg_runs, message_entry, paint, tool_entry};

// ---------------------------------------------------------------------------
// The band's margins
// ---------------------------------------------------------------------------

/// WHEN a banded card closes, THEN its closing margin row SHALL carry the code
/// surface across the paint width, and the pad row the plan keeps under the block
/// SHALL carry the pane's own background: the band's two ends are rows of the
/// entry, and the row between two blocks is the plane's — the row the TUI leaves
/// untouched.
#[test]
fn test_renderer_bg_band_close_carries_the_code_surface_and_no_pad_row() -> Result<()> {
    // -- Setup & Fixtures
    let theme = slots_theme();
    let entry = tool_entry(
        "edit",
        r#"{"path":"a.rs"}"#,
        Some(diff_display("@@ -1 +1 @@\n-old\n+new")),
    );
    let rows = render_with_margins(&entry, 40, true, &theme);
    let bare = render_with_margins(&entry, 40, false, &theme);

    // -- Exec
    let closing = rows.last().ok_or("the band's closing margin row")?;

    // -- Check: the band's own margin closes the block, and no pad row follows
    // it — the component's margin and the boundary's spacer add, never compete.
    assert_rows_carry(
        std::slice::from_ref(closing),
        &[band_of(theme.code_surface)],
    );
    assert_eq!(
        strip_ansi(closing),
        " ".repeat(40),
        "the closing margin is cells: {closing:?}"
    );
    assert_eq!(
        strip_ansi(bare.last().ok_or("the bare frame closes too")?),
        "",
        "colors off writes no cell the surface would paint"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// The pair gaps
// ---------------------------------------------------------------------------

/// WHEN a user turn paints next to another block, THEN its own margin rows SHALL
/// carry the user surface under the block's rail, and the pair's one gap row the
/// pane's base: the box bleeds no row of the plane's spacing.
#[test]
fn test_renderer_bg_user_box_bleeds_its_own_margins() -> Result<()> {
    // -- Setup & Fixtures
    let theme = slots_theme();
    let prompt = message_entry(MessageRole::User, "a prompt");
    let answer = message_entry(MessageRole::Assistant, "an answer");
    let user_surface = band_of(theme.user_surface);
    let base = band_of(theme.base);

    // -- Exec
    let after_user = render_entries(&[prompt.clone(), answer.clone()], 40, true, &theme);
    let before_user = render_entries(&[answer.clone(), prompt.clone()], 40, true, &theme);
    let after = spacer_rows(&[prompt.clone(), answer], 40);
    let before = spacer_rows(
        &[message_entry(MessageRole::Assistant, "an answer"), prompt],
        40,
    );

    // -- Check: the pair's one gap row is the pane's own, in both orders.
    assert_eq!(after.len(), 1, "user → assistant opens one bare gap row");
    assert_rows_carry(&[after_user[after[0]].clone()], std::slice::from_ref(&base));
    assert_eq!(before.len(), 1, "assistant → user opens one bare gap row");
    assert_rows_carry(
        &[before_user[before[0]].clone()],
        std::slice::from_ref(&base),
    );

    // -- Check: the block's own top and bottom margins bleed its surface, under its
    // rail — whichever side of the pair the block stands on.
    let after_block = frame_plan(&[message_entry(MessageRole::User, "a prompt")], 40);
    let block_rows = after_block
        .items
        .first()
        .ok_or("the block is planned")?
        .rect
        .rows;
    let pairs = [(&after_user, 0usize), (&before_user, before[0] + 1)];
    for (frame, top) in pairs {
        for offset in [0, block_rows - 1] {
            let margin = frame
                .get(top + offset)
                .ok_or("the block's own margin row")?;
            assert_rows_carry(
                std::slice::from_ref(margin),
                std::slice::from_ref(&user_surface),
            );
            assert!(
                strip_ansi(margin).starts_with("╎ "),
                "the margin row keeps the box's rail: {margin:?}"
            );
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Test Support
// ---------------------------------------------------------------------------

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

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

/// The frame rows the rules spend between the two entries of `entries`.
fn spacer_rows(entries: &[TranscriptEntry], width: usize) -> Vec<usize> {
    frame_plan(entries, width)
        .items
        .iter()
        .filter(|item| item.entry.is_none())
        .map(|item| item.rect.row)
        .collect()
}

/// The entry's rows as the drawer writes them.
fn render_with_margins(
    entry: &TranscriptEntry,
    width: usize,
    use_color: bool,
    theme: &Theme,
) -> Vec<String> {
    paint(entry, width, false, 0, use_color, theme)
}

/// The rows a whole frame paints at `width`, gap rows included: the one plan's
/// own blocks, drawn by one backend.
fn render_entries(
    entries: &[TranscriptEntry],
    width: usize,
    use_color: bool,
    theme: &Theme,
) -> Vec<String> {
    let plan = frame_plan(entries, width);
    let mut backend = TtyBackend::new(use_color);
    plan.paint(&mut backend, theme);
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

/// Assert every row paints one of `allowed` and nothing else.
fn assert_rows_carry(rows: &[String], allowed: &[String]) {
    assert!(!rows.is_empty(), "the entry paints rows");
    for row in rows {
        let runs = bg_runs(row);
        assert!(!runs.is_empty(), "every row paints a surface: {row:?}");
        for run in runs {
            assert!(
                allowed.contains(&run),
                "row paints {run:?}, one of {allowed:?}: {row:?}"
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
        if ch == '\u{1b}' {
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

fn diff_display(content: &str) -> Display {
    Display {
        title: None,
        sections: vec![DisplaySection {
            label: None,
            kind: ContentKind::Diff {
                language: "diff".to_string(),
                path: "a.rs".to_string(),
            },
            content: content.to_string(),
            stats: None,
        }],
    }
}
