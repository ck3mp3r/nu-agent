//! ARCH-13: the surfaces hold the transcript and encode its rows; the spacing
//! rules stay in the drawer.
//!
//! Three fixture trees pin the matcher: a planted `agnt-tty`-shaped seam, a
//! planted `agnt-tui`-shaped pair of sites, and the clean surface the invariant
//! describes. Nothing planted is `pub`, so the full-source scan is what sees it.
//! The fourth driver is the real tree, and its gate is the seam's deletion, not a
//! term dropped from the list.

use crate::architecture::{Workspace, arch_13_surface_spacing_purity};

use super::super::support::{self, ARCH_13, Result};

// region:    --- Fixtures

/// The two surfaces the check reads.
const TTY: &str = "agnt-tty";
const TUI: &str = "agnt-tui";

/// The one file every fixture writes.
const SOURCE: &str = "rogue.rs";

/// An `agnt-tty`-shaped seam: a function that decides a gap, the drawer's answer
/// as a call, the seam's data carrier, a spacer construction, and the manager's
/// pair rule.
const TTY_SEAM: &str = "\
fn echo_spacing() -> usize {
    0
}

fn draw(plan: &FramePlan) -> usize {
    let rows = EchoRows { rows: Vec::new() };
    let spacer = Spacer::bleeding();
    let gap = plan.between(EntryFamily::Call, EntryFamily::Result);
    let spacing = prompt_spacing(1, 2);
    0
}
";

/// An `agnt-tui`-shaped pair: a spacer literal and a scoped call into the
/// manager's closing rule.
const TUI_SEAM: &str = "\
fn draw(manager: &TranscriptManager) -> Spacer {
    let spacer = Spacer { rows: Vec::new() };
    let closing = TranscriptManager::closing(EntryFamily::Call);
    spacer
}
";

/// The surface the invariant describes: the manager held, the plan asked for and
/// walked, the rows encoded, and the spacer type read. The ordinary `row` name is
/// not a term either, so a table's `row(..)` and a record's `.row()` pass.
const CLEAN_SURFACE: &str = "\
struct View {
    manager: TranscriptManager,
    planner: LayoutPlanner,
}

impl View {
    fn draw(&self, ctx: &RowContext) -> Vec<RowIR> {
        let plan: FramePlan = self.planner.plan(ctx);
        let mut out = Vec::new();
        for item in &plan.items {
            for row in &item.rows {
                out.push(encode_row(row, ctx));
            }
        }
        let padded = table::row(&out);
        let label = status.row().label();
        let spacer: Option<Spacer> = None;
        out
    }
}
";

// endregion: --- Fixtures

// region:    --- Drivers

/// WHEN the tree carries the interim seam's tty side, THEN the assertion SHALL
/// report every planted site, each at its own line and nothing else.
#[test]
fn test_surface_arch_13_flags_the_tty_seam() -> Result<()> {
    // -- Setup & Fixtures
    let root = support::fixture_root("arch-13-tty-seam")?;
    support::write_source(&root, TTY, SOURCE, TTY_SEAM)?;
    let ws = Workspace::from_root(&root)?;

    // -- Exec
    let found = arch_13_surface_spacing_purity(&ws);

    // -- Check
    assert_eq!(found.len(), 5, "{found:#?}");
    assert_eq!(found[0].assertion, ARCH_13);
    let rendered: Vec<String> = found.iter().map(ToString::to_string).collect();
    assert_eq!(
        rendered,
        [
            "ARCH-13 agnt-tty/src/rogue.rs:1: surface names `echo_spacing`",
            "ARCH-13 agnt-tty/src/rogue.rs:6: surface names `EchoRows`",
            "ARCH-13 agnt-tty/src/rogue.rs:7: surface constructs `Spacer::bleeding`",
            "ARCH-13 agnt-tty/src/rogue.rs:8: surface calls `between`",
            "ARCH-13 agnt-tty/src/rogue.rs:9: surface names `prompt_spacing`",
        ]
    );
    Ok(())
}

/// WHEN the tree carries the tui side's spacer literal and scoped rule call,
/// THEN the assertion SHALL report both and nothing else.
#[test]
fn test_surface_arch_13_flags_the_tui_shapes() -> Result<()> {
    // -- Setup & Fixtures
    let root = support::fixture_root("arch-13-tui-shapes")?;
    support::write_source(&root, TUI, SOURCE, TUI_SEAM)?;
    let ws = Workspace::from_root(&root)?;

    // -- Exec
    let found = arch_13_surface_spacing_purity(&ws);

    // -- Check
    let rendered: Vec<String> = found.iter().map(ToString::to_string).collect();
    assert_eq!(
        rendered,
        [
            "ARCH-13 agnt-tui/src/rogue.rs:2: surface constructs a `Spacer`",
            "ARCH-13 agnt-tui/src/rogue.rs:3: surface calls `closing`",
        ]
    );
    Ok(())
}

/// WHEN a surface holds the transcript and only encodes the rows a plan carries,
/// THEN the assertion SHALL report nothing.
#[test]
fn test_surface_arch_13_passes_the_clean_surface() -> Result<()> {
    // -- Setup & Fixtures
    let root = support::fixture_root("arch-13-clean-surface")?;
    support::write_source(&root, TUI, SOURCE, CLEAN_SURFACE)?;
    let ws = Workspace::from_root(&root)?;

    // -- Exec
    let found = arch_13_surface_spacing_purity(&ws);

    // -- Check
    assert!(found.is_empty(), "{found:#?}");
    Ok(())
}

/// WHEN the assertion runs against today's tree, THEN it SHALL report nothing,
/// and both surfaces SHALL have been scanned and parsed so an empty walk cannot
/// pass.
#[test]
fn test_surface_arch_13_surfaces_hold_no_spacing_logic() -> Result<()> {
    // -- Setup & Fixtures
    let ws = Workspace::load()?;
    let surface = |prefix: &str| {
        ws.sources()
            .iter()
            .filter(|(label, _)| label.starts_with(prefix))
            .map(|(label, _)| label.as_str())
            .collect::<Vec<_>>()
    };
    let tui = surface("agnt-tui/src/");
    let tty = surface("agnt-tty/src/");
    let unparsed: Vec<&&str> = tui
        .iter()
        .chain(&tty)
        .filter(|label| ws.rust_file(label).is_none())
        .collect();

    // -- Exec
    let found = arch_13_surface_spacing_purity(&ws);

    // -- Check
    assert!(
        !tui.is_empty() && !tty.is_empty(),
        "both surfaces must be loaded: tui {}, tty {}",
        tui.len(),
        tty.len()
    );
    assert!(
        unparsed.is_empty(),
        "every surface source must parse: {unparsed:?}"
    );
    assert!(found.is_empty(), "{found:#?}");
    Ok(())
}

// endregion: --- Drivers
