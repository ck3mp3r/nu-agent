//! The notice lane: who may publish a persisted notice.
//!
//! A footer warning is transient feedback — the surface shows it while it shows,
//! and nothing persists it. The record lane carries the reload path's own
//! producer only: the resolver's decode, which turns a persisted system line into
//! the row a resumed session folds. Every refusal the runtime reports (a
//! compaction that cannot run, an undo with nothing to put back, a sweep with
//! nothing to summarize, an undo abandoned at quit) narrates instead.

use std::path::Path;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The record constructor a persisted notice is published through.
const NOTICE_RECORD: &str = "SessionRecord::Notice(";

/// The one module allowed to construct one: the resolver's decode, which turns a
/// persisted system line into the row a resumed session folds.
const NOTICE_PRODUCERS: [&str; 1] = ["src/session/resolver/hydrate/records.rs"];

// endregion: --- Fixtures

/// WHEN the runtime's production sources are scanned, THE only sites that
/// construct a `SessionRecord::Notice` SHALL be the reload path's decode: every
/// compaction and undo refusal narrates its warning instead, so no footer warning
/// is ever persisted as transcript content.
#[test]
fn test_protocol_notice_records_have_one_producer_the_reload_decode() -> Result<()> {
    // -- Setup & Fixtures: every production source of this crate.
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");

    // -- Exec
    let sites = construction_sites(&src)?;

    // -- Check: one site per reload-path decoder, and no other module. The line
    // number is not pinned — the module is.
    let modules: Vec<&str> = sites
        .iter()
        .map(|site| {
            site.rsplit_once(':')
                .map_or(site.as_str(), |(module, _)| module)
        })
        .collect();
    assert_eq!(
        modules, NOTICE_PRODUCERS,
        "a notice record has one producer per reload-path decoder: {sites:?}"
    );
    Ok(())
}

// region:    --- Test Support

/// Every `module:line` that constructs a notice record, under `root`, in scan
/// order.
fn construction_sites(root: &Path) -> Result<Vec<String>> {
    let mut sites = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir)? {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            if path.extension().is_none_or(|ext| ext != "rs") {
                continue;
            }
            sites.extend(source_sites(root, &path)?);
        }
    }
    sites.sort();
    Ok(sites)
}

/// Every `module:line` one source file carries for [`NOTICE_RECORD`].
fn source_sites(root: &Path, path: &Path) -> Result<Vec<String>> {
    let Ok(source) = std::fs::read_to_string(path) else {
        return Ok(Vec::new());
    };
    let module = path
        .strip_prefix(root)
        .map_err(|e| format!("the source must sit under the crate root: {e}"))?
        .to_string_lossy();
    Ok(source
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains(NOTICE_RECORD))
        .map(|(index, _)| format!("src/{module}:{}", index + 1))
        .collect())
}

// endregion:    --- Test Support
