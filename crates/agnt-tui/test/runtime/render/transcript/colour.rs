//! The cross-surface colour oracle: one fixture, both surfaces, one ink per role.
//!
//! The transcript's rows are planned once, in `agnt-render`, and each surface
//! encodes them for its own target. This oracle drives one session through both:
//! the pane paints it into a terminal buffer, the drawer writes it as SGR text,
//! and for every role the fixture carries it asserts that the two agree on the
//! colour and the modifiers of the text that role paints.
//!
//! What is compared is the ink, never the bytes: the escape's parameter order is
//! each encoder's own business, so the TTY's sequence is read back into the
//! colour and the modifier set it denotes. The theme is compared as identity,
//! not as palette contents — both surfaces resolve the same `Theme`, so a theme
//! change moves the two together.
//!
//! Two things the text probes are out of reach of, named here rather than assumed
//! away. The head — the lane's gutter and the status cell — carries no needle the
//! text probes can address, so [`test_oracle_colour_lane_markers_agree_across_surfaces`]
//! reads it by column instead: the gutter is one run on both surfaces, so the
//! marker glyph's cell is the ink of every column of it. The status cell beside it
//! stays pinned by each surface's own table. And a role no session record reaches,
//! `Banner` above all, paints no row in either surface's transcript stream: the
//! banner is boot chrome on the pane and no row at all in the drawer. Its marker
//! answer is named by the inventory in `agnt-render`'s catalog tests, which needs no
//! record to state it.

// region:    --- Modules

#[path = "colour/fixtures.rs"]
mod fixtures;

use fixtures::*;

// endregion: --- Modules

use super::*;

use agnt_kernel::SessionRecord;
use agnt_render::Theme;
use agnt_render::transcript::render::RowContext;
use agnt_tty::policy::{ContentTier, UiPolicy, Verbosity};
use agnt_tty::renderer::{RenderInput as DrawerInput, UiRenderer};
use agnt_tty::transcript_view::TranscriptView;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::style::{Color as TerminalColor, Modifier, Style};

use crate::interaction::reducer::RenderInput;

/// The transcript's width, as both surfaces see it.
const WIDTH: usize = 48;
/// The pane the transcript is drawn in: the drawer's width, plus the two columns
/// the pane reserves on its right.
const COLUMNS: u16 = 50;
/// A height taller than the fixture, used to measure the frame before the oracle
/// is painted at its own row count.
const TALL: u16 = 80;

/// WHEN the fixture's records fold into both surfaces, THEN every role the
/// fixture paints SHALL wear the same colour and the same modifiers on both: the
/// pane's painted cell and the visual the drawer's SGR denotes.
///
/// One run reports every role that disagrees, not the first: the list is what
/// says whether a divergence is the one the slice set out to close.
#[test]
fn test_oracle_colour_every_role_agrees_across_surfaces() -> Result<()> {
    // -- Setup & Fixtures
    let records = fixture();

    // -- Exec
    let divergences: Vec<String> = PROBES
        .iter()
        .filter_map(|probe| {
            assert_ink_agrees(&records, probe)
                .err()
                .map(|error| format!("{}: {error}", probe.role))
        })
        .collect();

    // -- Check
    assert!(
        divergences.is_empty(),
        "the two surfaces paint the same role in different ink ({}):\n  {}",
        divergences.len(),
        divergences.join("\n  "),
    );
    Ok(())
}

/// WHEN the fixture's records fold into both surfaces, THEN every lane marker the
/// fixture paints a glyph for SHALL wear the same ink on both — the accent its lane
/// names and the one dim the rail carries.
///
/// The gutter is one run on both surfaces, so the marker's cell is the ink of the
/// whole head gutter: the indent and the cursor slot cannot wear another.
///
/// One run reports every marker that disagrees, not the first.
#[test]
fn test_oracle_colour_lane_markers_agree_across_surfaces() -> Result<()> {
    // -- Setup & Fixtures
    let records = fixture();

    // -- Exec
    let divergences: Vec<String> = MARKER_PROBES
        .iter()
        .filter_map(|probe| {
            assert_marker_ink_agrees(&records, probe)
                .err()
                .map(|error| format!("{}: {error}", probe.role))
        })
        .collect();

    // -- Check
    assert!(
        divergences.is_empty(),
        "the two surfaces paint a lane marker in different ink ({}):\n  {}",
        divergences.len(),
        divergences.join("\n  "),
    );
    Ok(())
}

// region:    --- Pane

/// The pane's painted frame for one session: the terminal it painted into, the
/// theme both surfaces resolve, and its content rows as `(frame row, text)` — the
/// boot chrome above them left out.
struct Pane {
    terminal: Terminal<TestBackend>,
    theme: Theme,
    rows: Vec<(u16, String)>,
}

/// The pane's painted frame for `records`.
fn pane(records: &[SessionRecord]) -> Result<Pane> {
    let mut coord = RuntimeCoordinator::new(COLUMNS, TALL, None);
    for record in records {
        coord.reduce_render_input(RenderInput::Record(record));
    }
    // One paint settles the measure; the frame then paints at its own height, so
    // the pane neither bottom-aligns nor scrolls it.
    let _ = render_transcript_pane_to_backend(&mut coord, COLUMNS, TALL, true, 0);
    let rows = coord.state.scroll.total_visual_rows;
    let chrome = coord
        .state
        .boot_chrome
        .rows(&RowContext::new(WIDTH, false, 0))
        .len();
    let height = u16::try_from(chrome.saturating_add(rows))?;
    let terminal = render_transcript_pane_to_backend(&mut coord, COLUMNS, height, true, 0);

    let theme = Theme::from(&coord.theme.palette);
    let mut painted = Vec::new();
    for y in chrome..usize::from(height) {
        let Ok(y) = u16::try_from(y) else {
            return Err("the frame's rows fit a terminal".into());
        };
        let text: String = (0..COLUMNS - 2)
            .map(|x| cell_symbol(&terminal, x, y))
            .collect();
        painted.push((y, text.trim_end().to_string()));
    }
    Ok(Pane {
        terminal,
        theme,
        rows: painted,
    })
}

/// The ink the pane's cell at `(x, y)` is painted with.
fn cell_ink(style: Style) -> Ink {
    Ink {
        fg: match style.fg {
            Some(TerminalColor::Rgb(r, g, b)) => Some((r, g, b)),
            _ => None,
        },
        bold: style.add_modifier.contains(Modifier::BOLD),
        dim: style.add_modifier.contains(Modifier::DIM),
        italic: style.add_modifier.contains(Modifier::ITALIC),
        underline: style.add_modifier.contains(Modifier::UNDERLINED),
    }
}

// endregion: --- Pane

// region:    --- Drawer

/// The rows the drawer writes for `records`, under `theme`.
fn drawer_rows(records: &[SessionRecord], theme: Theme) -> Vec<String> {
    let mut view = TranscriptView::new(std::io::sink(), WIDTH, true, policy(), theme);
    for record in records {
        view.draw(DrawerInput::Record(record));
    }
    view.pending_rows()
}

/// The policy the drawer paints at: no suppression, the full content.
fn policy() -> UiPolicy {
    UiPolicy {
        quiet: false,
        verbosity: Verbosity::Normal,
        tier: ContentTier::Bodies,
    }
}

// endregion: --- Drawer

// region:    --- Ink

/// The ink one run of text wears: its colour and its modifier set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ink {
    /// The foreground, as the RGB triple the surface names. `None` is no
    /// foreground named at all: the terminal's own default.
    fg: Option<(u8, u8, u8)>,
    bold: bool,
    dim: bool,
    italic: bool,
    underline: bool,
}

impl Ink {
    /// This ink with no foreground resolved to `fallback`: the pane's body text,
    /// which every row of it sits on. A drawer row that names no foreground is a
    /// row the terminal prints in its own default, and the pane's default is the
    /// theme's body text — the one equivalence this oracle states.
    fn over(self, fallback: (u8, u8, u8)) -> Self {
        Self {
            fg: Some(self.fg.unwrap_or(fallback)),
            ..self
        }
    }
}

/// The ink an SGR parameter list denotes, or `None` for the reset and for a list
/// that names no parameter at all.
fn sgr_ink(params: &str) -> Option<Ink> {
    let codes: Vec<u32> = params
        .split(';')
        .filter_map(|raw| raw.parse::<u32>().ok())
        .collect();
    if codes.is_empty() || codes == [0] {
        return None;
    }
    let mut ink = Ink {
        fg: None,
        bold: false,
        dim: false,
        italic: false,
        underline: false,
    };
    let mut index = 0;
    while let Some(&code) = codes.get(index) {
        match code {
            1 => ink.bold = true,
            2 => ink.dim = true,
            3 => ink.italic = true,
            4 => ink.underline = true,
            // An extended foreground: `38;2;R;G;B`.
            38 => {
                let channels = codes.get(index + 2..index + 5)?;
                ink.fg = Some((
                    u8::try_from(channels[0]).ok()?,
                    u8::try_from(channels[1]).ok()?,
                    u8::try_from(channels[2]).ok()?,
                ));
                index += 4;
            }
            // An extended background, which this oracle does not compare.
            48 => index += 4,
            _ => {}
        }
        index += 1;
    }
    Some(ink)
}

/// One row of the drawer's text, cut into the runs its escapes paint: each
/// run's ink, when it names one, and its text.
fn drawer_runs(row: &str) -> Vec<(Option<Ink>, String)> {
    let mut runs = Vec::new();
    for (index, chunk) in row.split('\u{1b}').enumerate() {
        if index == 0 {
            if !chunk.is_empty() {
                runs.push((None, chunk.to_string()));
            }
            continue;
        }
        let Some(rest) = chunk.strip_prefix('[') else {
            continue;
        };
        let Some((params, text)) = rest.split_once('m') else {
            continue;
        };
        if !text.is_empty() {
            runs.push((sgr_ink(params), text.to_string()));
        }
    }
    runs
}

// endregion: --- Ink

// region:    --- Assertions

/// Both surfaces paint `probe`'s text with the same ink.
fn assert_ink_agrees(records: &[SessionRecord], probe: &Probe) -> Result<()> {
    // -- Setup & Fixtures: the pane paints the records, in its own theme.
    let pane = pane(records)?;
    let theme = pane.theme;
    let body = (theme.text.r, theme.text.g, theme.text.b);

    // -- Exec: the cell the pane starts the role's text on.
    let hits: Vec<&(u16, String)> = pane
        .rows
        .iter()
        .filter(|(_, text)| text.contains(probe.needle))
        .collect();
    let [(y, text)] = hits.as_slice() else {
        return Err(format!(
            "the pane paints `{}` on {} row(s): {:?}",
            probe.needle,
            hits.len(),
            pane.rows
        )
        .into());
    };
    let byte = text
        .find(probe.needle)
        .ok_or_else(|| format!("the pane's row carries `{}`: {text:?}", probe.needle))?;
    let x = u16::try_from(text[..byte].chars().count())?;
    let first = probe
        .needle
        .chars()
        .next()
        .ok_or("a probe names a non-empty needle")?;
    let painted = cell_ink(pane.terminal.backend().buffer()[(x, *y)].style());
    let cell = cell_symbol(&pane.terminal, x, *y);
    if !cell.starts_with(first) {
        return Err(
            format!("the needle starts a cell the pane paints: {cell:?} in {text:?}").into(),
        );
    }

    // -- Exec: the run the drawer writes the same text in.
    let drawer = drawer_rows(records, theme);
    let hits: Vec<&String> = drawer
        .iter()
        .filter(|row| row.contains(probe.needle))
        .collect();
    let [row] = hits.as_slice() else {
        return Err(format!(
            "the drawer paints `{}` on {} row(s): {drawer:?}",
            probe.needle,
            hits.len()
        )
        .into());
    };
    let (ink, run) = drawer_runs(row)
        .into_iter()
        .find(|(_, text)| text.contains(probe.needle))
        .ok_or_else(|| format!("a drawer run carries `{}`: {row:?}", probe.needle))?;
    let denoted = ink
        .ok_or_else(|| format!("the drawer names the ink of `{run}`: {row:?}"))?
        .over(body);

    // -- Check: the same colour and the same modifiers, modifier for modifier.
    let painted = painted.over(body);
    if painted != denoted {
        return Err(format!(
            "the pane paints `{}` with {painted:?}, where the drawer denotes {denoted:?}",
            probe.needle,
        )
        .into());
    }
    Ok(())
}

/// Both surfaces paint `probe`'s marker glyph with the same ink, on every row that
/// carries it.
///
/// A marker is addressed by its lane's column rather than by a needle: the notice
/// lane's dot is a glyph the entry's own text can spell too, so the column its lane
/// reserves is what tells the rail from the prose beside it.
fn assert_marker_ink_agrees(records: &[SessionRecord], probe: &MarkerProbe) -> Result<()> {
    // -- Setup & Fixtures: the pane paints the records, in its own theme.
    let pane = pane(records)?;
    let theme = pane.theme;
    let body = (theme.text.r, theme.text.g, theme.text.b);
    let glyph = probe.marker.chars().next();

    // -- Exec: the cell the pane starts each row's marker on.
    let mut painted = Vec::new();
    for (y, text) in &pane.rows {
        if text.chars().nth(probe.column) != glyph {
            continue;
        }
        let x = u16::try_from(probe.column)?;
        painted.push(cell_ink(pane.terminal.backend().buffer()[(x, *y)].style()).over(body));
    }

    // -- Exec: the run the drawer opens the same row with.
    let drawer = drawer_rows(records, theme);
    let mut denoted = Vec::new();
    for row in &drawer {
        let Some((ink, run)) = drawer_runs(row).into_iter().next() else {
            continue;
        };
        if run.chars().nth(probe.column) != glyph {
            continue;
        }
        let ink = ink.ok_or_else(|| format!("the drawer names the ink of `{run}`: {row:?}"))?;
        denoted.push(ink.over(body));
    }

    // -- Check: both surfaces paint it, one ink per surface, and the same one.
    let (Some(pane_first), Some(drawer_first)) = (painted.first(), denoted.first()) else {
        return Err(format!(
            "both surfaces paint `{}` at column {}: the pane on {} row(s), the drawer on {}",
            probe.marker,
            probe.column,
            painted.len(),
            denoted.len(),
        )
        .into());
    };
    for ink in &painted {
        if ink != pane_first {
            return Err(format!(
                "the pane paints `{}` in two inks: {painted:?}",
                probe.marker
            )
            .into());
        }
    }
    for ink in &denoted {
        if ink != drawer_first {
            return Err(format!(
                "the drawer paints `{}` in two inks: {denoted:?}",
                probe.marker
            )
            .into());
        }
    }
    if pane_first != drawer_first {
        return Err(format!(
            "the pane paints `{}` with {pane_first:?}, where the drawer denotes {drawer_first:?}",
            probe.marker,
        )
        .into());
    }
    Ok(())
}

// endregion: --- Assertions
