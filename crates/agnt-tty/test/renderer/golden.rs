//! The cross-backend golden: the TTY's content rows are the plain backend's
//! rows for the same entry at its lane budget, and the color gate only adds
//! escapes.
//!
//! The gallery is the fixture source (design §3.4/§4.3). Two backends are
//! compared here: the plain baseline that every styled backend must carry, and
//! the TTY. The TUI's content parity is pinned by the cross-surface golden in
//! `agnt-tui`'s tests, which renders the same entries through the pane widgets.

use agnt_render::catalog::{LaneKind, LaneLine};
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::{Color, Gallery, PlainBackend, Theme, ThemeName};

use super::support::{bg_runs, item, paint};

/// The status glyph a gallery entry draws at the clock the fixtures are pinned
/// to.
fn status_glyph(entry: &TranscriptEntry) -> Option<&'static str> {
    match entry {
        TranscriptEntry::Tool(tool) => Some(tool.status.indicator_char(0)),
        TranscriptEntry::Task(task) => Some(task.status.indicator_char(0)),
        TranscriptEntry::Reasoning(reasoning) => Some(reasoning.status.indicator_char(0)),
        TranscriptEntry::Message(_) | TranscriptEntry::Notice(_) | TranscriptEntry::Banner(_) => {
            None
        }
    }
}

// ---------------------------------------------------------------------------
// Same field, same rows
// ---------------------------------------------------------------------------

/// Every gallery entry renders the same content rows through both backends —
/// the same field projection, wrapped at the entry's own lane budget and opened
/// with the lane's head (criterion 1).
#[test]
fn test_golden_tty_rows_match_plain_rows() -> Result<()> {
    // -- Setup & Fixtures
    let width = Gallery::WIDTH;

    // -- Exec & Check
    for sample in Gallery::samples() {
        let plain = plain_rows(&sample.entry, width);
        let tty = tty_rows(&sample.entry, width, false);
        let stripped = strip_decoration(&sample.entry, &tty)?;
        assert_eq!(
            stripped, plain,
            "{} content rows must match the plain backend",
            sample.name
        );
    }
    Ok(())
}

/// The decorated rows are the golden fixtures: one exact head per family, and
/// the lane's own continuation head on every row below row 0.
#[test]
fn test_golden_decorated_rows_per_family() -> Result<()> {
    // -- Setup & Fixtures: the row-0 head and the continuation head each family
    // draws, as the pane draws them.
    let expected = [
        ("message", "╎ ", "╎ "),
        ("tool", "  ⚙ ✓ ", "    "),
        ("tool-result", "  ⚙ ✓ ", "    "),
        ("task", "  ≡ ✓ ", "    "),
        ("notice", "  · ", "    "),
        ("tool-diff", "  ⚙ ✓ ", "    "),
        ("message-blank-lines", "  ", "  "),
        ("reasoning-rail", "  ✻ ✓ ", "    "),
    ];

    // -- Exec
    let samples = Gallery::samples();

    // -- Check: one sample per family, each carrying its own heads.
    assert_eq!(
        samples.len(),
        expected.len() + 1,
        "one sample per family, the banner aside"
    );
    for (name, head, continuation) in expected {
        let sample = samples
            .iter()
            .find(|sample| sample.name == name)
            .ok_or("the gallery carries every family")?;
        let rows = tty_rows(&sample.entry, Gallery::WIDTH, false);
        let first = rows.first().ok_or("a decorated row")?;
        assert!(first.starts_with(head), "{name} row 0 head: {first:?}");
        for row in rows.iter().skip(1) {
            assert!(
                row.starts_with(continuation) || row == continuation.trim_end(),
                "{name} continuation head: {row:?}"
            );
        }
    }

    // -- Check: the banner centers its head with its content.
    let banner = samples
        .iter()
        .find(|sample| sample.name == "banner")
        .ok_or("the gallery carries the banner")?;
    assert_eq!(
        tty_rows(&banner.entry, Gallery::WIDTH, false),
        [format!("{}{}", " ".repeat(18), "nu-agent")]
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Color gate
// ---------------------------------------------------------------------------

/// With color on, stripping the escapes returns the color-off rows, and escapes
/// appear exactly where a span carries styling (criterion 2).
///
/// A row the entry leaves blank is the one difference: with color on it carries
/// the cells of the surface it sits on, because a surface paints no cell a row
/// does not have, and with color off it stays the bare row the plain baseline
/// carries. Both are the same row with nothing to say.
#[test]
fn test_golden_ansi_gate_strips_to_the_color_off_rows() -> Result<()> {
    // -- Setup & Fixtures
    let width = Gallery::WIDTH;
    let mut styled_samples = 0usize;

    // -- Exec & Check
    for sample in Gallery::samples() {
        let plain_color = tty_rows(&sample.entry, width, false);
        let raw = tty_rows(&sample.entry, width, true);
        let stripped = trimmed_rows(&raw);
        assert_eq!(
            stripped,
            trimmed_rows(&plain_color),
            "{} ANSI-stripped rows must equal the color-off rows",
            sample.name
        );
        let has_escape = raw.iter().any(|row| row.contains('\x1b'));
        assert_eq!(
            has_escape,
            raw != plain_color,
            "{} escapes appear exactly where styling applies",
            sample.name
        );
        if has_escape {
            styled_samples += 1;
        }
    }
    assert!(
        styled_samples > 0,
        "at least one gallery sample must carry styled spans"
    );
    Ok(())
}

/// The rows with their escapes dropped and their trailing blanks cut: the cells
/// a surface paints past the last word are the surface's, not the row's text, so
/// only the words are compared.
fn trimmed_rows(rows: &[String]) -> Vec<String> {
    rows.iter()
        .map(|row| strip_ansi(row).trim_end().to_string())
        .collect()
}

// ---------------------------------------------------------------------------
// Diff bands
// ---------------------------------------------------------------------------

/// The diff sample's rows carry the theme's own slots: a body row carries its
/// add or remove tint, the rows of the band carry the code surface, and the call
/// row that opens the entry carries the pane's base. No surface paints a tint of
/// its own.
#[test]
fn test_golden_diff_bands_are_the_theme_slots() -> Result<()> {
    // -- Setup & Fixtures
    let sample = Gallery::samples()
        .into_iter()
        .find(|sample| sample.name == "tool-diff")
        .ok_or("the gallery carries the diff sample")?;
    let theme = Theme::from(&ThemeName::CatppuccinMocha.resolve());
    let add = band_of(theme.diff_add_bg);
    let remove = band_of(theme.diff_remove_bg);
    let code = band_of(theme.code_surface);
    let base = band_of(theme.base);
    let slots = [base.clone(), code.clone(), add.clone(), remove.clone()];

    // -- Exec
    let plain = tty_rows(&sample.entry, Gallery::WIDTH, false);
    let rows = tty_rows(&sample.entry, Gallery::WIDTH, true);

    // -- Check
    let mut saw_add = false;
    let mut saw_remove = false;
    let mut saw_code = false;
    let mut saw_base = false;
    for (plain_row, row) in plain.iter().zip(&rows) {
        let runs = bg_runs(row);
        assert!(!runs.is_empty(), "every row paints a surface: {row:?}");
        for run in &runs {
            assert!(
                slots.contains(run),
                "a row paints a theme slot only ({run}): {row:?}"
            );
        }
        let body = plain_row.trim_start();
        if body.starts_with('+') && !body.starts_with("+++ ") {
            assert!(
                runs.iter().all(|run| *run == add),
                "an added row carries the add band: {row:?}"
            );
        } else if body.starts_with('-') && !body.starts_with("--- ") {
            assert!(
                runs.iter().all(|run| *run == remove),
                "a removed row carries the remove band: {row:?}"
            );
        }
        saw_add |= runs.contains(&add);
        saw_remove |= runs.contains(&remove);
        saw_code |= runs.contains(&code);
        saw_base |= runs.contains(&base);
    }
    assert!(saw_add, "an added row carries the add band");
    assert!(saw_remove, "a removed row carries the remove band");
    assert!(saw_code, "the band carries the code surface");
    assert!(saw_base, "the call row carries the pane's base");
    Ok(())
}

// ---------------------------------------------------------------------------
// Test Support
// ---------------------------------------------------------------------------

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The background SGR run a color paints.
fn band_of(color: Color) -> String {
    format!("48;2;{};{};{}", color.r, color.g, color.b)
}

fn tty_rows(entry: &TranscriptEntry, width: usize, use_color: bool) -> Vec<String> {
    let theme = Theme::from(&ThemeName::CatppuccinMocha.resolve());
    paint(entry, width, false, 0, use_color, &theme)
}

fn plain_rows(entry: &TranscriptEntry, width: usize) -> Vec<String> {
    use agnt_render::TranscriptBackend;

    let mut backend = PlainBackend::default();
    backend.paint_item(&item(entry, width, false, 0), &Theme::default());
    backend.output().to_vec()
}

/// Drop each row's own head — the lane's row-0 head and, below it, the lane's
/// continuation head. What remains is the content the row carries.
///
/// A blank row carries no head: the band's margin row is the surface's, painted
/// across the row, so the lane opens nothing on it.
fn strip_decoration(entry: &TranscriptEntry, rows: &[String]) -> Result<Vec<String>> {
    let lane = LaneLine::new(LaneKind::of_entry(entry));
    let glyph = status_glyph(entry);
    let first = lane.head(glyph, false).text();
    let continuation = lane.head(None, true).text();
    rows.iter()
        .enumerate()
        .map(|(index, row)| {
            if row.is_empty() {
                return Ok(String::new());
            }
            // A centered lane shifts its head right by its own indent, so the
            // content is what follows the row's leading spaces.
            if lane.kind == LaneKind::Banner {
                return Ok(row.trim_start().to_string());
            }
            let head = if index == 0 { &first } else { &continuation };
            row.strip_prefix(head.as_str())
                .map(str::to_string)
                .ok_or_else(|| format!("row {row:?} must start with {head:?}").into())
        })
        .collect()
}

/// Drop ANSI SGR sequences: an escape starts at `\x1b` and ends at the next
/// `m`.
fn strip_ansi(text: &str) -> String {
    let mut stripped = String::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            for next in chars.by_ref() {
                if next == 'm' {
                    break;
                }
            }
        } else {
            stripped.push(ch);
        }
    }
    stripped
}
