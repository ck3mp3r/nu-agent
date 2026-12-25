//! ARCH-14: the nu engine crates stay inside their sanctioned adapter modules.
//!
//! Four fixture trees pin the rule: a neutral module naming an engine crate on a
//! path, a doc comment naming one in prose, a test-tree file naming one, and the
//! look-alike local names that must not fire. The fifth driver is the real tree,
//! whose gate is the allowlist, not a dropped term.

use crate::architecture::{Workspace, arch_14_nu_engine_boundary};

use super::support::{self, ARCH_14, Result};

// region:    --- Fixtures

/// A crate outside the allowlist.
const NEUTRAL: &str = "agnt-cli";

/// The adapter crate, whose whole tree a nu reference is sanctioned in.
const ADAPTER: &str = "agnt-plugin";

/// The one file every fixture writes.
const SOURCE: &str = "rogue.rs";

/// A neutral module naming an engine crate in a `use` tree and on a path.
///
/// The `use` item is assembled from two pieces so the test kit's own files never
/// spell one: what is parsed is the fixture text, and the test kit imports no
/// engine crate.
const ENGINE_IMPORT: &str = concat!(
    "use ",
    "nu_protocol::Span;\n\nfn widen(span: Span) -> nu_engine::Value {\n    todo!()\n}\n"
);

/// A neutral module naming an engine crate only in a doc comment.
const DOC_REFERENCE: &str = "\
/// The engine's own [`Signals`](nu_protocol::Signals) is swapped here.
pub struct Marker;
";

/// The look-alikes: a local function whose name starts with a crate's, a call to
/// it, a test-shaped name, and the `nu` binary in a string.
const LOCAL_NAMES: &str = "\
use crate::tools::handler::pre_authorize::nu_command;

fn nu_command(arguments: &str) -> Option<String> {
    let _ = arguments;
    None
}

#[test]
fn test_plugin_preview_replay_extracts_the_nu_command() {
    let _binary = \"nu -c 'echo hi'\";
    let _ = nu_command(\"echo hi\");
    let _ = pre_authorize::nu_command(\"echo hi\");
}
";

// endregion: --- Fixtures

// region:    --- Drivers

/// WHEN a neutral module names an engine crate in a use tree and on a path, THEN
/// the assertion SHALL report each site with the crate it names.
#[test]
fn test_engine_boundary_arch_14_flags_a_crate_path() -> Result<()> {
    // -- Setup & Fixtures
    let root = support::fixture_root("arch-14-crate-path")?;
    support::write_source(&root, NEUTRAL, SOURCE, ENGINE_IMPORT)?;
    let ws = Workspace::from_root(&root)?;

    // -- Exec
    let found = arch_14_nu_engine_boundary(&ws);

    // -- Check
    let rendered: Vec<String> = found.iter().map(ToString::to_string).collect();
    assert_eq!(
        rendered,
        [
            "ARCH-14 agnt-cli/src/rogue.rs:1: `nu_protocol` is an engine crate",
            "ARCH-14 agnt-cli/src/rogue.rs:3: `nu_engine` is an engine crate",
        ]
    );
    assert_eq!(found[0].assertion, ARCH_14);
    Ok(())
}

/// WHEN a neutral module names an engine crate only in a doc comment, THEN the
/// assertion SHALL report the comment's line: a reference in prose is a
/// reference.
#[test]
fn test_engine_boundary_arch_14_flags_a_doc_reference() -> Result<()> {
    // -- Setup & Fixtures
    let root = support::fixture_root("arch-14-doc-reference")?;
    support::write_source(&root, NEUTRAL, SOURCE, DOC_REFERENCE)?;
    let ws = Workspace::from_root(&root)?;

    // -- Exec
    let found = arch_14_nu_engine_boundary(&ws);

    // -- Check
    let rendered: Vec<String> = found.iter().map(ToString::to_string).collect();
    assert_eq!(
        rendered,
        ["ARCH-14 agnt-cli/src/rogue.rs:1: `nu_protocol` is an engine crate"]
    );
    Ok(())
}

/// WHEN a test-tree file names an engine crate, THEN the assertion SHALL report
/// it: the walk covers both trees of every crate.
#[test]
fn test_engine_boundary_arch_14_flags_a_test_tree_import() -> Result<()> {
    // -- Setup & Fixtures
    let root = support::fixture_root("arch-14-test-tree")?;
    support::write_test_source(&root, NEUTRAL, "case.rs", ENGINE_IMPORT)?;
    let ws = Workspace::from_root(&root)?;

    // -- Exec
    let found = arch_14_nu_engine_boundary(&ws);

    // -- Check
    let rendered: Vec<String> = found.iter().map(ToString::to_string).collect();
    assert_eq!(
        rendered,
        [
            "ARCH-14 agnt-cli/test/case.rs:1: `nu_protocol` is an engine crate",
            "ARCH-14 agnt-cli/test/case.rs:3: `nu_engine` is an engine crate",
        ]
    );
    Ok(())
}

/// WHEN a module only names a local function or a test whose name starts with a
/// crate's, THEN the assertion SHALL report nothing: a bare identifier is not a
/// crate reference.
#[test]
fn test_engine_boundary_arch_14_ignores_local_names() -> Result<()> {
    // -- Setup & Fixtures
    let root = support::fixture_root("arch-14-local-names")?;
    support::write_source(&root, NEUTRAL, SOURCE, LOCAL_NAMES)?;
    support::write_test_source(&root, NEUTRAL, "case.rs", LOCAL_NAMES)?;
    let ws = Workspace::from_root(&root)?;

    // -- Exec
    let found = arch_14_nu_engine_boundary(&ws);

    // -- Check
    assert!(found.is_empty(), "{found:#?}");
    Ok(())
}

/// WHEN the adapter crate names an engine crate, THEN the assertion SHALL report
/// nothing: that crate is the nu-plugin host adapter.
#[test]
fn test_engine_boundary_arch_14_allows_the_adapter_crate() -> Result<()> {
    // -- Setup & Fixtures
    let root = support::fixture_root("arch-14-adapter-crate")?;
    support::write_source(&root, ADAPTER, SOURCE, ENGINE_IMPORT)?;
    let ws = Workspace::from_root(&root)?;

    // -- Exec
    let found = arch_14_nu_engine_boundary(&ws);

    // -- Check
    assert!(found.is_empty(), "{found:#?}");
    Ok(())
}

/// WHEN the assertion runs against today's tree, THEN it SHALL report nothing,
/// and both trees SHALL have been loaded so an empty walk cannot pass.
#[test]
fn test_engine_boundary_arch_14_the_tree_is_clean() -> Result<()> {
    // -- Setup & Fixtures
    let ws = Workspace::load()?;
    let src = ws.sources().len();
    let test = ws.test_sources()?.len();

    // -- Exec
    let found = arch_14_nu_engine_boundary(&ws);

    // -- Check
    assert!(
        src > 0 && test > 0,
        "both trees must be loaded: src {src}, test {test}"
    );
    assert!(found.is_empty(), "{found:#?}");
    Ok(())
}

// endregion: --- Drivers
