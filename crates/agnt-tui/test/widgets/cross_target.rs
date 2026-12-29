//! The cross-target golden: one record stream, two encoders, the same frame.
//!
//! The families emit their rows once, in `agnt_render`, and the plan places them;
//! the pane encodes those rows into cells and the drawer into bytes. This suite
//! renders one model session through both and compares the frame — the entries'
//! own rows and the spacer rows between them — at a narrow and a wide pane. A
//! row one surface draws and the other does not, or a surface one paints and the
//! other leaves on the plane, fails here.

use agnt_render::transcript::entry::{MessageEntry, ReasoningEntry, ToolEntry, TranscriptEntry};
use agnt_render::transcript::ir::{
    ContentKind, Display, DisplaySection, MessageRole, RowSurface, ToolName,
};
use agnt_render::transcript::manager::TranscriptManager;
use agnt_render::transcript::render::{RowContext, RowIR};
use agnt_render::transcript::renderer::ItemStatus;
use agnt_render::{LayoutPlanner, Theme, ThemeName};
use agnt_runtime::protocol::events::ToolCall;
use agnt_tty::TtyBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::widgets::PaintCtx;
use crate::widgets::encode_row;

// region:    --- Frame rows

/// WHEN one session paints on both targets, THEN the pane's cells and the
/// drawer's rows SHALL be the same bytes over the whole frame — the entries' own
/// rows, their pad rows and the spacer rows between them — at any pane width.
#[test]
fn test_cross_target_session_paints_one_frame() -> Result<()> {
    // -- Setup & Fixtures
    let theme = Theme::from(&ThemeName::CatppuccinMocha.resolve());
    let entries = session();

    // -- Exec & Check
    for width in [40, 100] {
        let pane = pane_frame(&entries, width, &theme);
        let drawer = drawer_frame(&entries, width, &theme, false);
        assert_eq!(
            pane, drawer,
            "width {width}: the two encoders walk one stream"
        );
    }
    Ok(())
}

// endregion:    --- Frame rows

// region:    --- Spacer surfaces

/// WHEN a spacer row paints, THEN its surface SHALL be the contract's on both
/// targets: the user turn's own slot on the rows that border it, the pane's own
/// background everywhere else.
#[test]
fn test_cross_target_spacer_rows_carry_the_same_surface() -> Result<()> {
    // -- Setup & Fixtures
    let theme = Theme::from(&ThemeName::CatppuccinMocha.resolve());
    let width = 40;
    let entries = session();
    let frame = frame_rows(&entries, width);
    let painted = drawer_frame(&entries, width, &theme, true);
    let pane_bg = pane_row_backgrounds(&entries, width, &theme);

    // -- Exec & Check
    let mut spacers = 0;
    for (index, (spacer, row)) in frame.iter().enumerate() {
        if !spacer {
            continue;
        }
        spacers += 1;
        let slot = row
            .line
            .surface
            .map(|surface| surface_slot(surface, &theme));
        // The pane leaves a row that names no surface to the pane's own
        // background; the drawer writes that background out. The surface the row
        // names is the same on both.
        assert_eq!(
            pane_bg.get(index).copied().flatten(),
            slot,
            "the pane paints the spacer's surface at row {index}"
        );
        assert_eq!(
            drawer_background(painted.get(index).ok_or("the drawer paints every row")?),
            Some(slot.unwrap_or_else(|| terminal(theme.base))),
            "the drawer paints the spacer's surface at row {index}"
        );
    }
    assert!(spacers > 0, "the fixture frames spacer rows");
    Ok(())
}

/// WHEN a row sits on the user surface, THEN both targets SHALL draw the block's
/// rail on it: the block's own margin rows keep the gutter the block keeps.
#[test]
fn test_cross_target_bled_rows_keep_the_rail() -> Result<()> {
    // -- Setup & Fixtures
    let theme = Theme::from(&ThemeName::CatppuccinMocha.resolve());
    let width = 40;
    let entries = session();
    let frame = frame_rows(&entries, width);
    let pane = pane_frame(&entries, width, &theme);
    let drawer = drawer_frame(&entries, width, &theme, false);
    let rail = agnt_render::catalog::LaneKind::User.continuation_marker();
    let rail = rail.trim_end();

    // -- Exec & Check
    let mut bled = 0;
    for (index, (_, row)) in frame.iter().enumerate() {
        if row.line.surface != Some(RowSurface::User) {
            continue;
        }
        bled += 1;
        assert!(
            pane.get(index).is_some_and(|row| row.starts_with(rail)),
            "the pane draws the block's rail at row {index}: {:?}",
            pane.get(index)
        );
        assert!(
            drawer.get(index).is_some_and(|row| row.starts_with(rail)),
            "the drawer draws the block's rail at row {index}: {:?}",
            drawer.get(index)
        );
    }
    assert!(bled > 0, "the fixture paints rows on the user surface");
    Ok(())
}

// endregion:    --- Spacer surfaces

// region:    --- Support

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The session every golden renders: a user turn, a reasoning rail, a banded and
/// an unbanded call, an assistant reply, and a second user turn.
fn session() -> Vec<TranscriptEntry> {
    vec![
        message(MessageRole::User, "hello there"),
        TranscriptEntry::Reasoning(ReasoningEntry {
            status: ItemStatus::Done,
            thinking: Some("weighing the options".to_string()),
            redacted: false,
            elapsed_millis: Some(1_200),
        }),
        tool(
            "edit",
            Some(Display {
                title: None,
                sections: vec![DisplaySection {
                    label: None,
                    kind: ContentKind::Code {
                        language: "nu".to_string(),
                    },
                    content: "let a = 1".to_string(),
                    stats: None,
                }],
            }),
        ),
        tool(
            "read",
            Some(Display {
                title: None,
                sections: vec![DisplaySection {
                    label: None,
                    kind: ContentKind::Plain,
                    content: "the file's body".to_string(),
                    stats: None,
                }],
            }),
        ),
        message(MessageRole::Assistant, "the reply"),
        message(MessageRole::User, "thanks"),
    ]
}

fn message(role: MessageRole, markdown: &str) -> TranscriptEntry {
    TranscriptEntry::Message(MessageEntry {
        role,
        markdown: markdown.to_string(),
        timestamp_millis: None,
        model: None,
        agent: None,
    })
}

fn tool(name: &str, display: Option<Display>) -> TranscriptEntry {
    TranscriptEntry::Tool(ToolEntry {
        call: ToolCall::new(
            ToolName(name.to_string()),
            agnt_runtime::tools::handler::ToolSource::Unknown,
            r#"{"path":"a.rs"}"#,
        ),
        preview: display,
        result: None,
        status: ItemStatus::Done,
        elapsed_millis: None,
        requested_seconds: None,
    })
}

/// Every row of the frame, in order, with whether it is a spacer row: the spacers
/// the plan's rules keep between entries and each entry's own rows, as the one
/// plan over the item list places them.
fn frame_rows(entries: &[TranscriptEntry], width: usize) -> Vec<(bool, RowIR)> {
    let plan = plan_of(entries, width);
    plan.items
        .iter()
        .flat_map(|item| {
            let spacer = item.entry.is_none();
            item.rows.iter().cloned().map(move |row| (spacer, row))
        })
        .collect()
}

/// The one plan over `entries`, at `width`.
fn plan_of(entries: &[TranscriptEntry], width: usize) -> agnt_render::FramePlan {
    let mut manager = TranscriptManager::default();
    for entry in entries {
        manager.append(entry.clone());
    }
    LayoutPlanner::plan(&manager, &RowContext::new(width, false, 0))
}

/// The frame's rows as the pane paints them: every row encoded into cells, then
/// read back as glyphs.
fn pane_frame(entries: &[TranscriptEntry], width: usize, theme: &Theme) -> Vec<String> {
    let rows = frame_rows(entries, width);
    pane_rows(rows.iter().map(|(_, row)| row), width, theme)
        .into_iter()
        .map(|(text, _)| text)
        .collect()
}

/// Every row's glyphs and the background its first cell carries.
fn pane_rows<'a>(
    rows: impl Iterator<Item = &'a RowIR> + Clone,
    width: usize,
    theme: &Theme,
) -> Vec<(String, Option<ratatui::style::Color>)> {
    let columns = u16::try_from(width).unwrap_or(u16::MAX);
    let rows: Vec<&RowIR> = rows.collect();
    let height = u16::try_from(rows.len()).unwrap_or(u16::MAX);
    let mut buf = Buffer::empty(Rect::new(0, 0, columns, height));
    for (y, row) in rows.iter().enumerate() {
        encode_row(
            &mut buf,
            u16::try_from(y).unwrap_or(u16::MAX),
            width,
            row,
            ctx(theme),
        );
    }
    (0..height)
        .map(|y| {
            let text: String = (0..columns)
                .filter_map(|x| buf.cell((x, y)))
                .map(|cell| cell.symbol())
                .collect();
            let bg = buf.cell((0, y)).and_then(|cell| cell.style().bg);
            let bg = bg.filter(|bg| *bg != ratatui::style::Color::Reset);
            (text.trim_end().to_string(), bg)
        })
        .collect()
}

/// The frame's first cell background per row, as the pane paints them.
fn pane_row_backgrounds(
    entries: &[TranscriptEntry],
    width: usize,
    theme: &Theme,
) -> Vec<Option<ratatui::style::Color>> {
    let rows = frame_rows(entries, width);
    pane_rows(rows.iter().map(|(_, row)| row), width, theme)
        .into_iter()
        .map(|(_, bg)| bg)
        .collect()
}

/// The frame's rows as the drawer writes them.
fn drawer_frame(
    entries: &[TranscriptEntry],
    width: usize,
    theme: &Theme,
    use_color: bool,
) -> Vec<String> {
    let mut backend = TtyBackend::new(use_color);
    plan_of(entries, width).paint(&mut backend, theme);
    backend
        .into_rows()
        .iter()
        .map(|row| row.trim_end().to_string())
        .collect()
}

/// The background a drawer row paints, as the terminal color it writes, or
/// `None` when the row carries no background run.
fn drawer_background(row: &str) -> Option<ratatui::style::Color> {
    let start = row.find("48;2;")? + "48;2;".len();
    let run = &row[start..];
    let end = run.find('m')?;
    let mut parts = run[..end]
        .split(';')
        .filter_map(|part| part.parse::<u8>().ok());
    let (r, g, b) = (parts.next()?, parts.next()?, parts.next()?);
    Some(ratatui::style::Color::Rgb(r, g, b))
}

/// The theme slot a surface paints.
fn surface_slot(
    surface: agnt_render::transcript::ir::RowSurface,
    theme: &Theme,
) -> ratatui::style::Color {
    let slot = match surface {
        agnt_render::transcript::ir::RowSurface::User => theme.user_surface,
        agnt_render::transcript::ir::RowSurface::Code => theme.code_surface,
    };
    terminal(slot)
}

/// A backend-neutral color as the terminal color the drawer writes.
fn terminal(color: agnt_render::Color) -> ratatui::style::Color {
    ratatui::style::Color::Rgb(color.r, color.g, color.b)
}

fn ctx(theme: &Theme) -> PaintCtx<'_> {
    PaintCtx {
        theme,
        now_millis: 0,
    }
}

// endregion:    --- Support
