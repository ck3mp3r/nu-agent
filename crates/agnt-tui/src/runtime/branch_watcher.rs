use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use tokio::sync::mpsc;

/// Spawns a filesystem watcher on git ref files and signals a channel whenever
/// a tracked file changes (e.g. an external `git checkout`).
///
/// This is event-driven: no polling. The render loop selects on the returned
/// receiver and refreshes the branch only when a change event actually fires.
///
/// Each distinct parent directory is watched once: one parent can serve several
/// targets (`.git/HEAD` and `packed-refs` both live in `.git`), and a repeated
/// watch on the same directory is up to the platform. A directory that cannot
/// be watched is logged and skipped, so one odd ref path never costs the other
/// targets their events; the call fails only when no directory could be
/// watched at all.
pub(crate) fn spawn_branch_watcher(
    watch_targets: Vec<PathBuf>,
    signal_tx: mpsc::Sender<()>,
) -> Result<RecommendedWatcher, String> {
    let mut watcher = RecommendedWatcher::new(
        move |result: notify::Result<Event>| {
            if let Ok(_event) = result {
                let _ = signal_tx.try_send(());
            }
        },
        notify::Config::default(),
    )
    .map_err(|e| format!("failed to create git branch watcher: {e}"))?;

    // Watch the parent dir so changes (create/delete/rename) to the ref
    // file are observed, not just in-place writes.
    let parents = watch_targets
        .iter()
        .map(|target| {
            target
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."))
        })
        .collect::<BTreeSet<_>>();

    let mut registered = 0usize;
    let mut failures = Vec::new();

    for dir in parents {
        match watcher.watch(&dir, RecursiveMode::NonRecursive) {
            Ok(()) => registered += 1,
            Err(e) => {
                log::warn!("git branch watcher skipped {}: {e}", dir.display());
                failures.push(format!("{}: {e}", dir.display()));
            }
        }
    }

    if registered == 0 && !failures.is_empty() {
        return Err(format!(
            "failed to watch any git ref directory: {}",
            failures.join("; ")
        ));
    }

    Ok(watcher)
}

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/runtime/branch_watcher.rs"]
mod branch_watcher_test;

// endregion: --- Tests
