//! The `/plugins` panel's goldens: the panel's table, the highlighted plugin's details,
//! the dash a declaration-less cell carries, and the error style a skipped row wears.

use crate::tty_loop::LoopPaint;
use crate::tty_loop::facts::PluginCell;
use crate::tty_loop::paint::display_width;
use crate::view::TtyView;

use super::super::support::plain;
use super::support::{
    highlight, loaded, painted, plugins_head, plugins_header, plugins_row_marked, plugins_width,
    query_head,
};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// One panel paint over `plugins`: the drawer reads the filtered list the panel hands it,
/// the filter its head names, and the row its marker covers.
fn panel(
    plugins: &[PluginCell],
    filter: &str,
    selected: Option<usize>,
    width: usize,
    paint: &LoopPaint,
) -> Vec<String> {
    let rows: Vec<&PluginCell> = plugins.iter().collect();
    rows.panel_rows(filter, selected, width, paint)
}

/// The two plugins the goldens run: one that loaded and one the host skipped.
fn plugins() -> [PluginCell; 2] {
    [
        loaded("planner", "1.2.0"),
        PluginCell::Skipped {
            name: "broken".to_string(),
            error: "manifest declares no name".to_string(),
        },
    ]
}

// endregion:    --- Fixtures

/// WHEN `/plugins` paints, THEN the panel is its table: the title with the controls line it
/// carries, the column names, one row per plugin in load order, and the highlighted
/// plugin's details under a blank row.
#[test]
fn test_panel_plugins_paints_the_panel_table() -> Result<()> {
    // -- Exec
    let rows = panel(
        &plugins(),
        "",
        Some(0),
        plugins_width(),
        &LoopPaint::default(),
    );

    // -- Check
    assert_eq!(
        rows,
        vec![
            plugins_head(),
            plugins_header(),
            plugins_row_marked(highlight(), "planner", "1.2.0", "loaded"),
            plugins_row_marked("  ", "broken", "\u{2014}", "skipped"),
            String::new(),
            "Plugin: planner (loaded)".to_string(),
            "Version: 1.2.0".to_string(),
            "Capabilities: on_prompt".to_string(),
            "Tools: count_words".to_string(),
            "Commands: count".to_string(),
        ]
    );
    Ok(())
}

/// WHEN the highlight moves, THEN the details follow it — the panel reads the plugin the
/// row names, never the first one.
#[test]
fn test_panel_plugins_details_follow_the_highlight() -> Result<()> {
    // -- Exec
    let rows = panel(
        &plugins(),
        "",
        Some(1),
        plugins_width(),
        &LoopPaint::default(),
    );

    // -- Check
    assert_eq!(
        rows[3],
        plugins_row_marked(highlight(), "broken", "\u{2014}", "skipped")
    );
    assert_eq!(rows[5], "Plugin: broken (skipped)");
    assert_eq!(rows[6], "Error: manifest declares no name");
    Ok(())
}

/// WHEN a filter narrows the table, THEN the head row states the query in place of the
/// controls line.
#[test]
fn test_panel_plugins_states_the_filter_in_the_head() -> Result<()> {
    // -- Exec
    let rows = panel(
        &plugins(),
        "bro",
        Some(0),
        plugins_width(),
        &LoopPaint::default(),
    );

    // -- Check
    assert_eq!(rows[0], query_head("bro"));
    Ok(())
}

/// WHEN the panel highlights nothing — a filter that leaves no row — THEN the table paints
/// its columns and no details.
#[test]
fn test_panel_plugins_paints_no_details_without_a_row() -> Result<()> {
    // -- Exec
    let rows = panel(&[], "zzz", None, plugins_width(), &LoopPaint::default());

    // -- Check
    assert_eq!(
        rows,
        vec![query_head("zzz"), plugins_header()],
        "the head and the column names, and no details"
    );
    Ok(())
}

/// WHEN the host skipped the highlighted plugin, THEN its details carry the error that
/// stopped it and no declaration the plugin does not have.
#[test]
fn test_panel_plugins_details_read_the_skipped_reason() -> Result<()> {
    // -- Setup & Fixtures
    let plugins = [PluginCell::Skipped {
        name: "broken".to_string(),
        error: "manifest declares no name".to_string(),
    }];

    // -- Exec
    let rows = panel(
        &plugins,
        "",
        Some(0),
        plugins_width(),
        &LoopPaint::default(),
    );

    // -- Check
    assert_eq!(
        rows.last().map(String::as_str),
        Some("Error: manifest declares no name")
    );
    assert_eq!(rows[3], "");
    assert_eq!(rows[4], "Plugin: broken (skipped)");
    Ok(())
}

/// WHEN a loaded plugin declares no version, THEN its cells carry the dash the panel prints
/// instead of inventing one — in the row, in the details, and in a declaration list it left
/// empty.
#[test]
fn test_panel_plugins_keeps_the_dash_for_what_it_does_not_declare() -> Result<()> {
    // -- Setup & Fixtures
    let plugins = [PluginCell::Loaded {
        name: "bare".to_string(),
        version: String::new(),
        capabilities: Vec::new(),
        tools: Vec::new(),
        commands: Vec::new(),
    }];

    // -- Exec
    let rows = panel(
        &plugins,
        "",
        Some(0),
        plugins_width(),
        &LoopPaint::default(),
    );

    // -- Check
    assert_eq!(
        rows[2],
        plugins_row_marked(highlight(), "bare", "\u{2014}", "loaded")
    );
    assert_eq!(rows[5], "Version: \u{2014}");
    assert_eq!(rows[6], "Capabilities: \u{2014}");
    assert_eq!(rows[7], "Tools: \u{2014}");
    assert_eq!(rows[8], "Commands: \u{2014}");
    Ok(())
}

/// WHEN the host skipped a plugin, THEN its row wears the error style and a loaded one does
/// not: the panel draws the skipped row apart from a running one.
#[test]
fn test_panel_plugins_paints_the_skipped_row_in_the_error_style() -> Result<()> {
    // -- Exec
    let rows = panel(&plugins(), "", Some(0), plugins_width(), &painted());

    // -- Check
    let theme = agnt_render::Theme::from(&agnt_render::ThemeName::CatppuccinMocha.resolve());
    let body = format!("38;2;{};{};{}", theme.text.r, theme.text.g, theme.text.b);
    let error = format!("38;2;{};{};{}", theme.error.r, theme.error.g, theme.error.b);
    assert!(
        rows[2].contains(&body) && !rows[2].contains(&error),
        "a loaded row carries the base ink and no warning colour: {:?}",
        rows[2]
    );
    assert!(
        rows[3].contains(&error),
        "a skipped row is drawn in the error style's own colour: {:?}",
        rows[3]
    );
    assert_eq!(
        plain(&rows[3]),
        plugins_row_marked("  ", "broken", "\u{2014}", "skipped")
    );
    Ok(())
}

/// WHEN the paint width cannot hold the table's columns, THEN the panel drops the version's
/// column before the state's, and no row reaches past the paint width at any width the
/// surface may be given.
#[test]
fn test_panel_plugins_fits_every_paint_width() -> Result<()> {
    // -- Setup & Fixtures
    let plugins = [loaded("planner", "1.2.0")];

    // -- Exec & Check
    for width in 10..=120 {
        let rows = panel(&plugins, "", Some(0), width, &LoopPaint::default());
        assert!(
            rows.iter().all(|row| display_width(row) <= width),
            "every row fits {width} columns: {rows:?}"
        );
    }

    // -- Check: the version's column drops before the state's.
    let narrow = panel(&plugins, "", Some(0), 25, &LoopPaint::default());
    let header = plain(&narrow[1]);
    let header = header.trim_start();
    assert!(
        header.starts_with("Name") && header.ends_with("State"),
        "the state's column outlives the version's: {header:?}"
    );
    assert!(
        !header.contains("Version"),
        "the version's column is the one the narrow table drops: {header:?}"
    );
    Ok(())
}
