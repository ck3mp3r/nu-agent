//! The pure half: the direction rules, pinned with injected inputs.
//!
//! No git, no file system, no process. Each driver states one rule of
//! [`crate::architecture::ledger_growth`], and [`super::driver`] applies them to
//! the real ledgers.

use crate::architecture::{Ledger, LedgerProbe, SANCTIONED_GROWTH, ledger_growth, ledger_key};

use super::super::support::Result;

// region:    --- Fixtures

/// The ledger file the pure fixtures record.
const LEDGER: &str = "crates/agnt-testkit/test/architecture/baselines_arch6/agnt_runtime.rs";

/// A recorded row.
const ROW: &str = "ARCH-6 agnt-runtime/src/a.rs:12: `Alpha` has no consumer outside `agnt-runtime`";

/// The same row after nine lines were inserted above its site.
const DRIFTED: &str =
    "ARCH-6 agnt-runtime/src/a.rs:21: `Alpha` has no consumer outside `agnt-runtime`";

/// A second row, in the same source file as [`ROW`].
const SIBLING: &str =
    "ARCH-6 agnt-runtime/src/a.rs:40: `Beta` has no consumer outside `agnt-runtime`";

/// A row in another source file.
const ELSEWHERE: &str =
    "ARCH-6 agnt-runtime/src/b.rs:7: `Gamma` has no consumer outside `agnt-runtime`";

/// [`ROW`] in another source file: the same item and the same claim, a new path.
const RELOCATED: &str =
    "ARCH-6 agnt-runtime/src/b.rs:21: `Alpha` has no consumer outside `agnt-runtime`";

/// The `agnt-a2a` ledger file.
const A2A_LEDGER: &str = "crates/agnt-testkit/test/architecture/baselines_arch6/agnt_a2a.rs";

/// A row the `agnt-a2a` ledger holds at the branch point and in the tree.
const A2A_KEPT: &str =
    "ARCH-6 agnt-a2a/src/card.rs:9: `SecurityScheme` has no consumer outside `agnt-a2a`";

/// The `agnt-a2a` row the record admits, as the ledger writes it.
const SANCTIONED_A2A_ROW: &str =
    "ARCH-6 agnt-a2a/src/error.rs:8: `IdentityKind` has no consumer outside `agnt-a2a`";

/// The `agnt-runtime` row the record admits, as the ledger writes it.
const SANCTIONED_RUNTIME_ROW: &str = "ARCH-6 agnt-runtime/src/orchestrator/external.rs:63: `BindingRefusal` has no consumer outside `agnt-runtime`";

/// [`SANCTIONED_A2A_ROW`] with one character of its detail changed.
const NEARLY_SANCTIONED_ROW: &str =
    "ARCH-6 agnt-a2a/src/error.rs:8: `IdentityKind` has no consumer outside `agnt-a2b`";

/// A row the record does not name, in the source file [`SANCTIONED_A2A_ROW`]
/// names.
const FRESH_A2A_ROW: &str =
    "ARCH-6 agnt-a2a/src/error.rs:9: `Fresh` has no consumer outside `agnt-a2a`";

/// The ruling both sanctioned rows cite.
const RULING: &str = "user-ordered identifier-binding surface, task 7ecec7c2, 2026-12-04";

// endregion: --- Fixtures

// region:    --- Drivers

/// WHEN a row carries a line number, THEN its key SHALL drop the line and keep
/// the rest, so line drift is not a different row.
#[test]
fn test_monotonicity_ledger_key_strips_the_line_number() -> Result<()> {
    // -- Setup & Fixtures
    let key = ledger_key(ROW);

    // -- Exec & Check
    assert_eq!(
        key,
        "ARCH-6 agnt-runtime/src/a.rs: `Alpha` has no consumer outside `agnt-runtime`"
    );
    assert_eq!(ledger_key(DRIFTED), key, "line drift is the same row");
    assert_eq!(
        ledger_key("a row with no line segment"),
        "a row with no line segment",
        "a row without a `:<digits>:` segment is its own key"
    );
    Ok(())
}

/// WHEN the tree holds a key the branch point did not, THEN the check SHALL
/// fail and name the added key.
#[test]
fn test_monotonicity_ledger_growth_flags_an_added_row() -> Result<()> {
    // -- Setup & Fixtures
    let base = [ledger(&[ROW])];
    let tree = [ledger(&[ROW, ELSEWHERE])];

    // -- Exec
    let direction = ledger_growth(&base, &tree, false, &[]);
    let grown = direction.growth();

    // -- Check
    assert_eq!(grown.len(), 1, "{grown:#?}");
    assert_eq!(grown[0].file(), LEDGER);
    assert_eq!(grown[0].rows().len(), 1);
    assert!(
        grown[0].rows()[0].contains("Gamma"),
        "the report must name the added key: {grown:#?}"
    );
    Ok(())
}

/// WHEN a row leaves the ledger, THEN the check SHALL pass: a shrink is the
/// direction the ratchet allows.
#[test]
fn test_monotonicity_ledger_growth_passes_on_a_shrink() -> Result<()> {
    // -- Setup & Fixtures
    let base = [ledger(&[ROW, SIBLING])];
    let tree = [ledger(&[ROW])];

    // -- Exec
    let direction = ledger_growth(&base, &tree, false, &[]);
    let grown = direction.growth();

    // -- Check
    assert!(grown.is_empty(), "a drain is not growth: {grown:#?}");
    Ok(())
}

/// WHEN every row keeps its key and only its line moved, THEN the check SHALL
/// pass: line drift is not growth.
#[test]
fn test_monotonicity_ledger_growth_passes_on_line_drift() -> Result<()> {
    // -- Setup & Fixtures
    let base = [ledger(&[ROW, SIBLING])];
    let tree = [ledger(&[DRIFTED, SIBLING])];

    // -- Exec
    let direction = ledger_growth(&base, &tree, false, &[]);
    let grown = direction.growth();

    // -- Check
    assert!(grown.is_empty(), "line drift is not growth: {grown:#?}");
    Ok(())
}

/// WHEN the branch changes the walk, THEN growth SHALL pass: a re-measure
/// re-records rows, and this is the branch allowed to.
#[test]
fn test_monotonicity_ledger_growth_passes_when_the_walk_changed() -> Result<()> {
    // -- Setup & Fixtures
    let base = [ledger(&[ROW])];
    let tree = [ledger(&[ROW, ELSEWHERE])];

    // -- Exec
    let direction = ledger_growth(&base, &tree, true, &[]);
    let grown = direction.growth();

    // -- Check
    assert!(grown.is_empty(), "a re-measure may grow: {grown:#?}");
    Ok(())
}

/// WHEN the ledger file does not exist at the branch point, THEN its rows SHALL
/// pass: a new crate's first census has no base to grow from.
#[test]
fn test_monotonicity_ledger_growth_passes_on_a_new_ledger_file() -> Result<()> {
    // -- Setup & Fixtures
    let base: Vec<Ledger> = Vec::new();
    let tree = [ledger(&[ROW, ELSEWHERE])];

    // -- Exec
    let direction = ledger_growth(&base, &tree, false, &[]);
    let grown = direction.growth();

    // -- Check
    assert!(grown.is_empty(), "a first census is not growth: {grown:#?}");
    Ok(())
}

/// WHEN a key is replaced by another key in the same source file, THEN the
/// check SHALL pass: a rename in place is not growth.
#[test]
fn test_monotonicity_ledger_growth_passes_on_a_same_file_swap() -> Result<()> {
    // -- Setup & Fixtures
    let base = [ledger(&[ROW])];
    let tree = [ledger(&[SIBLING])];

    // -- Exec
    let direction = ledger_growth(&base, &tree, false, &[]);
    let grown = direction.growth();

    // -- Check
    assert!(grown.is_empty(), "a same-file swap is a rename: {grown:#?}");
    Ok(())
}

/// WHEN a row keeps its item and its claim and changes source file, THEN the
/// check SHALL pass: a file split moved the site, not the item.
#[test]
fn test_monotonicity_ledger_growth_passes_on_a_cross_file_move() -> Result<()> {
    // -- Setup & Fixtures
    let base = [ledger(&[ROW, SIBLING])];
    let tree = [ledger(&[RELOCATED, SIBLING])];

    // -- Exec
    let direction = ledger_growth(&base, &tree, false, &[]);
    let grown = direction.growth();

    // -- Check
    assert!(
        grown.is_empty(),
        "a cross-file move is not growth: {grown:#?}"
    );
    Ok(())
}

/// WHEN a row of another detail arrives in a source file that took a moved row,
/// THEN the check SHALL fail: the move exempts the row it carries, not the file
/// it lands in.
#[test]
fn test_monotonicity_ledger_growth_flags_a_fresh_row_beside_a_moved_row() -> Result<()> {
    // -- Setup & Fixtures
    let base = [ledger(&[ROW])];
    let tree = [ledger(&[RELOCATED, ELSEWHERE])];

    // -- Exec
    let direction = ledger_growth(&base, &tree, false, &[]);
    let grown = direction.growth();

    // -- Check
    assert_eq!(grown.len(), 1, "{grown:#?}");
    assert_eq!(grown[0].rows().len(), 1, "{grown:#?}");
    assert!(
        grown[0].rows()[0].contains("Gamma"),
        "the report must name the fresh row: {grown:#?}"
    );
    Ok(())
}

/// WHEN a row keeps its detail but the ledger gave nothing up, THEN the check
/// SHALL fail: a move is a give-up and an arrival, so a second site of a kept
/// row is growth.
#[test]
fn test_monotonicity_ledger_growth_flags_a_second_site_of_a_kept_row() -> Result<()> {
    // -- Setup & Fixtures
    let base = [ledger(&[ROW])];
    let tree = [ledger(&[ROW, RELOCATED])];

    // -- Exec
    let direction = ledger_growth(&base, &tree, false, &[]);
    let grown = direction.growth();

    // -- Check
    assert_eq!(grown.len(), 1, "{grown:#?}");
    assert_eq!(grown[0].rows().len(), 1, "{grown:#?}");
    Ok(())
}

/// WHEN a key is replaced by a key of another detail in ANOTHER source file,
/// THEN the check SHALL fail: a different item in a new file is not a move.
#[test]
fn test_monotonicity_ledger_growth_flags_a_row_of_another_detail_in_another_file() -> Result<()> {
    // -- Setup & Fixtures
    let base = [ledger(&[ROW])];
    let tree = [ledger(&[ELSEWHERE])];

    // -- Exec
    let direction = ledger_growth(&base, &tree, false, &[]);
    let grown = direction.growth();

    // -- Check
    assert_eq!(grown.len(), 1, "{grown:#?}");
    assert_eq!(grown[0].rows().len(), 1);
    Ok(())
}

/// WHEN git is absent, the checkout is shallow, or `main` is absent, THEN the
/// driver SHALL skip with a printed reason and SHALL NOT fail.
#[test]
fn test_monotonicity_ledger_skip_reason_covers_an_unusable_checkout() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        (
            LedgerProbe {
                git: false,
                shallow: false,
                main: true,
            },
            true,
        ),
        (
            LedgerProbe {
                git: true,
                shallow: true,
                main: true,
            },
            true,
        ),
        (
            LedgerProbe {
                git: true,
                shallow: false,
                main: false,
            },
            true,
        ),
        (
            LedgerProbe {
                git: true,
                shallow: false,
                main: true,
            },
            false,
        ),
    ];

    // -- Exec & Check
    for (probe, skipped) in cases {
        let reason = probe.skip_reason();
        assert_eq!(reason.is_some(), skipped, "{probe:?}: {reason:?}");
        if let Some(reason) = reason {
            assert!(!reason.is_empty(), "{probe:?} must state why it skips");
        }
    }
    Ok(())
}

/// WHEN the record names an added row in its own ledger file, THEN the check
/// SHALL pass and name the ruling that admitted it.
#[test]
fn test_monotonicity_ledger_growth_consumes_the_recorded_sanctions() -> Result<()> {
    // -- Setup & Fixtures
    let base = [a2a(&[A2A_KEPT]), ledger(&[ROW])];
    let tree = [
        a2a(&[A2A_KEPT, SANCTIONED_A2A_ROW]),
        ledger(&[ROW, SANCTIONED_RUNTIME_ROW]),
    ];

    // -- Exec
    let direction = ledger_growth(&base, &tree, false, SANCTIONED_GROWTH);

    // -- Check
    assert!(
        direction.growth().is_empty(),
        "the record exhausts the growth it names: {:#?}",
        direction.growth()
    );
    assert_eq!(
        direction.consumed(),
        [RULING],
        "the check must name the ruling that admitted the rows"
    );
    Ok(())
}

/// WHEN the tree adds a row the record does not name, THEN the check SHALL fail
/// and name that row: the record consumes its own keys only.
#[test]
fn test_monotonicity_ledger_growth_flags_a_row_the_record_does_not_name() -> Result<()> {
    // -- Setup & Fixtures
    let base = [a2a(&[A2A_KEPT])];
    let tree = [a2a(&[A2A_KEPT, FRESH_A2A_ROW])];

    // -- Exec
    let direction = ledger_growth(&base, &tree, false, SANCTIONED_GROWTH);
    let grown = direction.growth();

    // -- Check
    assert_eq!(grown.len(), 1, "{grown:#?}");
    assert!(
        grown[0].rows()[0].contains("Fresh"),
        "the report must name the unrecorded row: {grown:#?}"
    );
    assert!(
        direction.consumed().is_empty(),
        "nothing was admitted: {:#?}",
        direction.consumed()
    );
    Ok(())
}

/// WHEN the tree adds a sanctioned row and an unrecorded row in one ledger,
/// THEN the check SHALL fail naming only the unrecorded row.
#[test]
fn test_monotonicity_ledger_growth_flags_only_the_unrecorded_row() -> Result<()> {
    // -- Setup & Fixtures
    let base = [a2a(&[A2A_KEPT])];
    let tree = [a2a(&[A2A_KEPT, SANCTIONED_A2A_ROW, FRESH_A2A_ROW])];

    // -- Exec
    let direction = ledger_growth(&base, &tree, false, SANCTIONED_GROWTH);
    let grown = direction.growth();

    // -- Check
    assert_eq!(grown.len(), 1, "{grown:#?}");
    assert_eq!(grown[0].rows().len(), 1, "{grown:#?}");
    assert!(
        grown[0].rows()[0].contains("Fresh"),
        "the report must name the unrecorded row: {grown:#?}"
    );
    assert_eq!(
        direction.consumed(),
        [RULING],
        "the sanctioned row was admitted, and the report must say so"
    );
    Ok(())
}

/// WHEN a sanctioned detail changes by one character, THEN the check SHALL fail:
/// the sanction is content-exact.
#[test]
fn test_monotonicity_ledger_growth_treats_a_changed_detail_as_growth() -> Result<()> {
    // -- Setup & Fixtures
    let base = [a2a(&[A2A_KEPT])];
    let tree = [a2a(&[A2A_KEPT, NEARLY_SANCTIONED_ROW])];

    // -- Exec
    let direction = ledger_growth(&base, &tree, false, SANCTIONED_GROWTH);
    let grown = direction.growth();

    // -- Check
    assert_eq!(
        grown.len(),
        1,
        "a changed detail is not the recorded key: {grown:#?}"
    );
    assert_eq!(grown[0].rows().len(), 1, "{grown:#?}");
    assert!(
        direction.consumed().is_empty(),
        "a changed detail admits nothing: {:#?}",
        direction.consumed()
    );
    Ok(())
}

/// WHEN a sanctioned key arrives in another ledger file, THEN the check SHALL
/// fail: a sanction admits its row in its own ledger and nowhere else.
#[test]
fn test_monotonicity_ledger_growth_consumes_a_sanction_only_in_its_own_ledger() -> Result<()> {
    // -- Setup & Fixtures
    let base = [ledger(&[ROW])];
    let tree = [ledger(&[ROW, SANCTIONED_A2A_ROW])];

    // -- Exec
    let direction = ledger_growth(&base, &tree, false, SANCTIONED_GROWTH);
    let grown = direction.growth();

    // -- Check
    assert_eq!(
        grown.len(),
        1,
        "the record names another ledger file: {grown:#?}"
    );
    assert!(
        direction.consumed().is_empty(),
        "the record admitted a key of another ledger: {:#?}",
        direction.consumed()
    );
    Ok(())
}

// endregion: --- Drivers

// region:    --- Support

/// A ledger of [`LEDGER`] holding `rows`.
fn ledger(rows: &[&str]) -> Ledger {
    Ledger::new(LEDGER, rows.iter().copied())
}

/// A ledger of [`A2A_LEDGER`] holding `rows`.
fn a2a(rows: &[&str]) -> Ledger {
    Ledger::new(A2A_LEDGER, rows.iter().copied())
}

// endregion: --- Support
