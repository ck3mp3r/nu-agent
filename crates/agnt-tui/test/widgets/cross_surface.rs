//! The cross-surface golden: one record, two surfaces, the same rows.
//!
//! The detector the port exists for. Every fixture family is rendered twice for
//! the same record — through this crate's widgets into a pane buffer, and through
//! `agnt-tty`'s drawer into text rows — and the two row sequences are compared
//! glyph for glyph, marker for marker. A drift on either side fails here, which
//! is the guarantee the two hand-maintained byte tables never gave.
//!
//! The comparison covers the blank rows too. A banded display body opens and
//! closes on a margin row of its own on both surfaces — the pane through
//! `CodeSurface::MARGIN_ROWS`, the drawer as a planned row — and the pad row the
//! planner keeps under the block is the pane's background on both: nothing a
//! record draws is a row one surface has and the other has not.

use agnt_render::catalog::LaneKind;
use agnt_render::transcript::entry::{ToolEntry, TranscriptEntry};
use agnt_render::transcript::ir::ToolName;
use agnt_render::transcript::renderer::ItemStatus;
use agnt_render::{Gallery, PlainBackend, RowRect, Theme, ThemeName};
use agnt_runtime::protocol::events::ToolCall;
use agnt_runtime::tools::handler::ToolSource;
use agnt_tty::TtyBackend;

use crate::widgets::RatatuiBackend;

// region:    --- Cross-surface rows

/// WHEN a record of any family paints on either surface, THEN the pane's cells
/// and the drawer's text rows SHALL be the same bytes: the cursor slot, the lane
/// marker, the status glyph and the content, row for row.
#[test]
fn test_cross_surface_every_family_paints_the_same_rows() -> Result<()> {
    // -- Setup & Fixtures
    let theme = Theme::from(&ThemeName::CatppuccinMocha.resolve());
    let width = Gallery::WIDTH;
    let samples = Gallery::samples();

    // -- Exec & Check
    assert!(!samples.is_empty(), "the gallery carries every family");
    for sample in &samples {
        let pane = pane_rows(&sample.entry, width, &theme);
        let text = tty_rows(&sample.entry, width, &theme);
        let (pane_content, pane_blanks) = split_padding(&pane);
        let (text_content, text_blanks) = split_padding(&text);
        assert_eq!(
            pane_content, text_content,
            "{} family: the pane's cells and the drawer's rows must agree",
            sample.name
        );
        assert_eq!(
            pane_blanks, text_blanks,
            "{} family: both surfaces draw the band's margins and no row besides",
            sample.name
        );
    }
    Ok(())
}

/// WHEN the same record paints on both surfaces, THEN each surface's row 0 SHALL
/// carry the same cells: one compositor, two media.
#[test]
fn test_cross_surface_row_heads_are_the_compositor_s() -> Result<()> {
    // -- Setup & Fixtures
    let theme = Theme::from(&ThemeName::CatppuccinMocha.resolve());
    let width = Gallery::WIDTH;

    // -- Exec & Check
    for sample in Gallery::samples() {
        let lane = LaneKind::of_entry(&sample.entry);
        let pane = pane_rows(&sample.entry, width, &theme);
        let text = tty_rows(&sample.entry, width, &theme);
        let first_pane = pane.first().ok_or("a pane row")?;
        let first_text = text.first().ok_or("a drawer row")?;
        // The banner centers its head with its content, so its leading spaces
        // are the centering rather than the head; every other lane starts at 0.
        assert_eq!(
            first_pane.trim_start_matches(' '),
            first_text.trim_start_matches(' '),
            "{} family: both surfaces draw the same row-0 head",
            sample.name
        );
        // The row reserves the lane's head. A blank margin row trims its trailing
        // blanks, so the head is read as the marker alone.
        let head = lane.marker().trim_end();
        assert!(
            first_text.trim_start().starts_with(head),
            "{} family: the row opens on the lane's head: {first_text:?}",
            sample.name
        );
    }
    Ok(())
}

// endregion: --- Cross-surface rows

// region:    --- Call row

/// WHEN one `nu` call renders, THEN the pane, the drawer and the plain baseline
/// SHALL draw one call row for it: the tool's identity and the entry's own
/// summary. A call that settled with a measure reads the time it took on every
/// surface, and a call with no measure reads the bound on every surface — one
/// record, three backends, one row.
#[test]
fn test_cross_surface_nu_call_row_is_one_row_on_three_backends() -> Result<()> {
    // -- Setup & Fixtures
    let theme = Theme::from(&ThemeName::CatppuccinMocha.resolve());
    let width = Gallery::WIDTH;
    let head = "  ⚙ ✓ ";

    // -- Exec & Check
    for (elapsed_millis, summary) in [(Some(1_200), "⏱ 1.2s"), (None, "⏱ 120s")] {
        let entry = nu_entry(elapsed_millis);
        let pane = pane_rows(&entry, width, &theme);
        let text = tty_rows(&entry, width, &theme);
        let plain = plain_rows(&entry, width, &theme);
        let pane_row = pane.first().ok_or("the pane's call row")?;
        let text_row = text.first().ok_or("the drawer's call row")?;
        let plain_row = plain.first().ok_or("the baseline's call row")?;
        let pane_body = pane_row
            .strip_prefix(head)
            .ok_or_else(|| format!("the pane's lane head: {pane_row:?}"))?;
        let text_body = text_row
            .strip_prefix(head)
            .ok_or_else(|| format!("the drawer's lane head: {text_row:?}"))?;
        assert_eq!(
            pane_body, text_body,
            "the pane and the drawer draw one call row: {pane_row:?} vs {text_row:?}"
        );
        assert_eq!(
            text_body,
            plain_row.as_str(),
            "the drawer and the baseline draw one call row: {text_row:?} vs {plain_row:?}"
        );
        assert_eq!(
            plain_row,
            &format!("nu {summary}"),
            "the row reads the entry's own summary: {plain_row:?}"
        );
    }
    Ok(())
}

// endregion: --- Call row

// region:    --- Support

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// One record's rows as the pane paints them: every cell of the entry's rect,
/// trailing blanks trimmed.
fn pane_rows(entry: &TranscriptEntry, width: usize, theme: &Theme) -> Vec<String> {
    let columns = u16::try_from(width).unwrap_or(u16::MAX);
    let rows = crate::test_support::entry_rows(entry, width);
    let height = u16::try_from(rows.max(1)).unwrap_or(u16::MAX);
    let mut backend = RatatuiBackend::new(columns, height);
    backend.set_now_millis(0);
    crate::test_support::paint_entry(&mut backend, entry, RowRect::new(0, width, rows), theme);
    let buffer = backend.buffer();
    (0..height)
        .map(|y| {
            let row: String = (0..columns)
                .filter_map(|x| buffer.cell((x, y)))
                .map(|cell| cell.symbol())
                .collect();
            row.trim_end().to_string()
        })
        .collect()
}

/// One record's rows as the drawer prints them, trailing blanks trimmed.
fn tty_rows(entry: &TranscriptEntry, width: usize, theme: &Theme) -> Vec<String> {
    use agnt_render::TranscriptBackend;

    let mut backend = TtyBackend::new(false);
    backend.paint_item(&crate::test_support::entry_item(entry, width), theme);
    backend
        .into_rows()
        .iter()
        .map(|row| row.trim_end().to_string())
        .collect()
}

/// The rows that carry content, and how many blank rows sat between them.
fn split_padding(rows: &[String]) -> (Vec<String>, usize) {
    let content: Vec<String> = rows.iter().filter(|row| !row.is_empty()).cloned().collect();
    let padding = rows.len() - content.len();
    (content, padding)
}

/// One record's rows as the plain baseline writes them: no lane marker, no rail.
fn plain_rows(entry: &TranscriptEntry, width: usize, theme: &Theme) -> Vec<String> {
    use agnt_render::TranscriptBackend;

    let mut backend = PlainBackend::default();
    backend.paint_item(&crate::test_support::entry_item(entry, width), theme);
    backend.output().to_vec()
}

/// The one record the call-row golden renders: a settled `nu` call that names a
/// command, with its measure or without it.
fn nu_entry(elapsed_millis: Option<u64>) -> TranscriptEntry {
    TranscriptEntry::Tool(ToolEntry {
        call: ToolCall::new(
            ToolName("nu".to_string()),
            ToolSource::Builtin,
            r#"{"command":"ls"}"#,
        ),
        preview: None,
        result: None,
        status: ItemStatus::Done,
        elapsed_millis,
    })
}

// endregion:    --- Support
