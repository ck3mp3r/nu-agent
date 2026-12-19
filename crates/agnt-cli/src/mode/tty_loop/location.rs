//! Where the session runs, as the mode reads it.
//!
//! The working path and the branch are session-environment facts. The repository
//! read lives here as a copy of the TUI's own contract: lifting it into the
//! runtime's environment seam moves ARCH-6 surface this slice may not record, so
//! the lift is its own task. This module is also the boundary that abbreviates the
//! user's home and nothing else — the view cuts the label to its budget, so what
//! is handed over here is the fact, not a line.
//!
//! The facts are read at loop open and read again at each turn end, and the loop's
//! status adopts every read: a branch that moved under a running session reaches
//! the footer without a process restart. Nothing watches the repository between
//! turn ends — the TUI's head-file watcher is its own.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::{fs, process::Command};

use agnt_runtime::conversation::contracts::RuntimeAccess;
use agnt_runtime::protocol::model_switching::ModelSwitching;
use agnt_tty::{LoopPosting, LoopStatus};

use super::turn::post;

// region:    --- Types

/// Where the session runs: the working path as this process sees it, and the branch
/// the repository under it has its HEAD on.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct SessionLocation {
    cwd_label: Option<String>,
    branch: Option<String>,
}

/// The git directory of the repository a working directory sits in.
#[derive(Debug, Clone)]
struct GitRepoContext {
    git_dir: PathBuf,
}

/// What a repository's `HEAD` names.
#[derive(Debug, Clone, PartialEq, Eq)]
enum HeadState {
    /// A symbolic reference, as `HEAD` spells it — usually `refs/heads/<branch>`.
    SymbolicRef(String),
    /// A detached head, as the commit's short sha.
    Detached(String),
}

// endregion: --- Types

// region:    --- Functions

/// Re-read where the session runs, and post the fresh status to the loop.
///
/// The mode calls this at loop open and at every turn end, so a branch that moved
/// while a turn ran reaches the footer without a process restart. The fresh facts
/// come back for the mode to bind: the switch answers a later picker row makes are
/// built from the location the mode holds, so a switch after a refresh names the
/// branch the repository has now.
pub(crate) async fn refresh_location<R>(
    runtime: &R,
    post_tx: &Sender<LoopPosting>,
) -> SessionLocation
where
    R: RuntimeAccess + ModelSwitching,
{
    let location = read_location(runtime.mcp_caller_cwd().map(Path::to_path_buf)).await;
    post(post_tx, LoopPosting::Status(location.status(runtime)));
    location
}

/// Read where the session runs, off the loop's task.
/// The branch read is a subprocess and a few ref files, so it goes to the blocking
/// pool: the loop's task is the one that paints, and no paint may wait on git.
async fn read_location(cwd: Option<PathBuf>) -> SessionLocation {
    match tokio::task::spawn_blocking(move || SessionLocation::read(cwd)).await {
        Ok(location) => location,
        Err(join_error) => {
            log::warn!("the session's location read failed: {join_error}");
            SessionLocation::default()
        }
    }
}

// endregion: --- Functions

// region:    --- Constructors

impl SessionLocation {
    /// Read the facts about where `cwd` runs the session.
    ///
    /// Blocking: the branch read runs `git rev-parse` and reads the repository's
    /// HEAD, so an async caller hands it to the blocking pool.
    pub(crate) fn read(cwd: Option<PathBuf>) -> Self {
        let Some(cwd) = cwd else {
            return Self::default();
        };
        Self {
            cwd_label: Some(cwd_label(&cwd)),
            branch: discover_branch_label(&cwd),
        }
    }
}

// endregion: --- Constructors

// region:    --- Methods

impl SessionLocation {
    /// The status a session opens as: the identity the runtime runs as, the window
    /// its model was resolved with, and where it runs.
    ///
    /// The identity travels as the runtime's own datum — the bare model the picker's
    /// rows are keyed on, and the reasoning level beside it — so the picker marks the
    /// model the session runs without re-reading a suffix out of a string. The
    /// persona's icon rides beside its identity for the same reason: the footer pairs
    /// the two, and the panel that names the identity bare reads it without one.
    pub(crate) fn status<R>(&self, runtime: &R) -> LoopStatus
    where
        R: ModelSwitching,
    {
        let active = runtime.active_model();
        LoopStatus::new(
            active.model,
            runtime.active_agent_identity().map(str::to_string),
        )
        .with_persona_icon(runtime.agent_icon().map(str::to_string))
        .with_reasoning_level(active.level)
        .with_context_window(runtime.max_context_tokens())
        .with_location(self.cwd_label.clone(), self.branch.clone())
    }
}

impl HeadState {
    /// The label a footer prints for this head: the branch the reference names, or
    /// the detached commit's short sha.
    fn branch_label(&self) -> Option<String> {
        match self {
            HeadState::SymbolicRef(reference) => match reference.strip_prefix("refs/heads/") {
                Some(branch) => Some(branch.to_string()),
                None if reference.is_empty() => None,
                None => Some(reference.clone()),
            },
            HeadState::Detached(short_sha) => {
                if short_sha.is_empty() {
                    None
                } else {
                    Some(short_sha.clone())
                }
            }
        }
    }
}

impl GitRepoContext {
    /// The state this repository's HEAD names, or `None` when HEAD is unreadable,
    /// empty, or names neither a reference nor a commit.
    fn read_head_state(&self) -> Option<HeadState> {
        let head_raw = fs::read_to_string(self.git_dir.join("HEAD")).ok()?;
        let head = head_raw.trim();
        if head.is_empty() {
            return None;
        }

        if let Some(reference) = head.strip_prefix("ref:") {
            let reference = reference.trim();
            if reference.is_empty() {
                return None;
            }
            return Some(HeadState::SymbolicRef(reference.to_string()));
        }

        let short = head
            .chars()
            .take_while(|ch| ch.is_ascii_hexdigit())
            .take(12)
            .collect::<String>();

        if short.len() >= 7 {
            Some(HeadState::Detached(short))
        } else {
            None
        }
    }
}

// endregion: --- Methods

// region:    --- Support

/// The branch label of the repository `cwd` sits in: the branch name, or the short
/// sha of a detached head. `None` when the directory sits in no repository.
fn discover_branch_label(cwd: &Path) -> Option<String> {
    let context = discover_git_repo_context(cwd)?;
    let head_state = context.read_head_state()?;
    head_state.branch_label()
}

/// The repository `cwd` sits in, or `None` when it sits in none.
fn discover_git_repo_context(cwd: &Path) -> Option<GitRepoContext> {
    let output = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(["rev-parse", "--absolute-git-dir"])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let git_dir = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim().to_string());
    if git_dir.as_os_str().is_empty() {
        return None;
    }

    Some(GitRepoContext { git_dir })
}

/// `cwd` as the footer's right end names it: the user's home is `~`.
///
/// The read is the mode's, at the mode boundary, because the environment is the
/// process's: a drawer that read `HOME` would be reading the world it draws.
fn cwd_label(cwd: &Path) -> String {
    let path = cwd.to_string_lossy();
    match std::env::var("HOME").ok().filter(|home| !home.is_empty()) {
        Some(home) => match path.strip_prefix(home.as_str()) {
            Some(rest) => format!("~{rest}"),
            None => path.into_owned(),
        },
        None => path.into_owned(),
    }
}

// endregion: --- Support
