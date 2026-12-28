//! The TTY loop's mode side: what applying a confirmed picker row answers the
//! loop, and what the re-read of the session's location posts beside it.

use std::path::Path;
use std::process::Command;
use std::{fs, sync::mpsc::Receiver};

use agnt_runtime::orchestrator::events::UiRequest;
use agnt_runtime::protocol::events::{PromptRecord, PromptStamps, SessionRecord};
use agnt_runtime::protocol::model_switching::ModelSwitching;
use agnt_runtime::protocol::picker::AgentPickerOption;
use agnt_runtime::session::SessionInfo;
use agnt_runtime::session::management::SessionPersistence;
use agnt_tty::policy::{ContentTier, UiPolicy, Verbosity};
use agnt_tty::{LoopPosting, LoopStatus, SelectorKind, SwitchReport};

use super::*;

use crate::mode::tty::TtyModeOptions;
use crate::mode::tty_loop::apply_selection;
use crate::mode::tty_loop::command::serve_command;
use crate::mode::tty_loop::location::{SessionLocation, refresh_location};

use super::support::*;

// region:    --- Fixtures

/// A runtime whose three switches answer with the outcomes it holds, and whose active
/// identities move when one applies.
struct SwitchRuntime {
    model: core::result::Result<(String, Option<u64>), String>,
    agent: core::result::Result<String, String>,
    attach: core::result::Result<Vec<SessionRecord>, String>,
    session_id: Option<String>,
    active_model: String,
    active_agent: Option<String>,
}

impl Default for SwitchRuntime {
    fn default() -> Self {
        Self {
            model: Err("this session switches no model".to_string()),
            agent: Err("this session switches no agent".to_string()),
            attach: Err("this session attaches nothing".to_string()),
            session_id: None,
            active_model: "test/model".to_string(),
            active_agent: None,
        }
    }
}

impl ModelSwitching for SwitchRuntime {
    async fn switch_model(
        &mut self,
        _model_spec: &str,
    ) -> core::result::Result<(String, Option<u64>), String> {
        let answer = self.model.clone()?;
        self.active_model.clone_from(&answer.0);
        Ok(answer)
    }

    async fn switch_agent(&mut self, _agent_name: &str) -> core::result::Result<String, String> {
        let identity = self.agent.clone()?;
        self.active_agent = Some(identity.clone());
        Ok(identity)
    }

    fn active_model_identity(&self) -> String {
        self.active_model.clone()
    }

    fn active_agent_identity(&self) -> Option<&str> {
        self.active_agent.as_deref()
    }

    fn max_context_tokens(&self) -> Option<u64> {
        None
    }
}

impl SessionPersistence for SwitchRuntime {
    async fn attach_session(
        &mut self,
        _session_id: &str,
    ) -> core::result::Result<Vec<SessionRecord>, String> {
        self.attach.clone()
    }

    fn current_session_id(&self) -> Option<&str> {
        self.session_id.as_deref()
    }
}

/// The surface a mode paints at, without a terminal: no escape, full content.
fn options() -> TtyModeOptions {
    TtyModeOptions {
        ui_policy: UiPolicy {
            quiet: false,
            verbosity: Verbosity::Normal,
            tier: ContentTier::Bodies,
        },
        is_terminal: false,
        theme_name: agnt_render::ThemeName::default(),
    }
}

/// One stored prompt: a row an attached transcript carries.
fn stored_prompt(text: &str) -> SessionRecord {
    SessionRecord::Prompt(PromptRecord {
        text: text.to_string(),
        stamps: PromptStamps::default(),
        task_id: None,
    })
}

/// The one answer the loop was handed.
fn report(rx: &std::sync::mpsc::Receiver<SwitchReport>) -> Result<SwitchReport> {
    rx.try_recv()
        .map_err(|err| format!("the loop was handed no answer: {err}").into())
}

/// Where the session runs, as a mode that read no working directory knows it.
///
/// A switch moves the identity the session runs as, never the directory it runs in,
/// so the fixture holds no location at all.
fn location() -> SessionLocation {
    SessionLocation::read(None)
}

/// The next posting the loop was handed.
fn posted(rx: &Receiver<LoopPosting>) -> Result<LoopPosting> {
    rx.try_recv()
        .map_err(|err| format!("the loop was handed no posting: {err}").into())
}

/// Every posting one typed command answered with, in order.
async fn served(runtime: &mut TranscriptRuntime, text: &str) -> Result<Vec<LoopPosting>> {
    let (tx, rx) = std::sync::mpsc::channel::<LoopPosting>();
    serve_command(runtime, &options(), text, &tx).await;
    drop(tx);
    let mut postings = Vec::new();
    while let Ok(posting) = rx.try_recv() {
        postings.push(posting);
    }
    Ok(postings)
}

/// One git command in `dir`, answering its trimmed stdout.
fn run_git(dir: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .args(args)
        .output()
        .map_err(|err| format!("git did not run: {err}"))?;
    if !output.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// A scratch repository under `path`, checked out on `branch`.
fn init_repo(path: &Path, branch: &str) -> Result<()> {
    fs::create_dir_all(path)?;
    run_git(path, &["init"])?;
    run_git(path, &["config", "user.email", "nu-agent@test.local"])?;
    run_git(path, &["config", "user.name", "nu-agent-test"])?;
    fs::write(path.join("README.md"), "seed\n")?;
    run_git(path, &["add", "README.md"])?;
    run_git(path, &["commit", "-m", "seed"])?;
    run_git(path, &["checkout", "-b", branch])?;
    Ok(())
}

// endregion:    --- Fixtures

// region:    --- Tests

/// WHEN a confirmed model row applies, THEN the loop is handed the identity now
/// active, so the row it paints names the model the next turn will use.
#[tokio::test]
async fn test_mode_tty_loop_apply_selection_answers_the_active_model() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = SwitchRuntime {
        model: Ok(("anthropic/claude-sonnet-4".to_string(), Some(200_000))),
        ..SwitchRuntime::default()
    };
    let (tx, rx) = std::sync::mpsc::channel::<SwitchReport>();
    let request = UiRequest::SwitchModel {
        spec: "anthropic/claude-sonnet-4".to_string(),
    };

    // -- Exec
    apply_selection(&mut runtime, &options(), request, &tx, &location()).await;

    // -- Check
    assert_eq!(
        report(&rx)?,
        SwitchReport::Model(Ok(LoopStatus::new("anthropic/claude-sonnet-4", None)))
    );
    Ok(())
}

/// WHEN a confirmed agent row applies, THEN the loop is handed the persona now
/// active.
#[tokio::test]
async fn test_mode_tty_loop_apply_selection_answers_the_active_agent() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = SwitchRuntime {
        agent: Ok("reviewer".to_string()),
        ..SwitchRuntime::default()
    };
    let (tx, rx) = std::sync::mpsc::channel::<SwitchReport>();
    let request = UiRequest::SwitchAgent {
        name: "reviewer".to_string(),
    };

    // -- Exec
    apply_selection(&mut runtime, &options(), request, &tx, &location()).await;

    // -- Check
    assert_eq!(
        report(&rx)?,
        SwitchReport::Agent(Ok(LoopStatus::new(
            "test/model",
            Some("reviewer".to_string())
        )))
    );
    Ok(())
}

/// WHEN a confirmed session row attaches, THEN the loop is handed that session's
/// transcript, so the user reads what they are now talking into; the identity the
/// store resolved is the log's, and the status line names it.
#[tokio::test]
async fn test_mode_tty_loop_apply_selection_repaints_the_attached_session() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = SwitchRuntime {
        attach: Ok(vec![stored_prompt("the plan")]),
        session_id: Some("sess-7".to_string()),
        ..SwitchRuntime::default()
    };
    let (tx, rx) = std::sync::mpsc::channel::<SwitchReport>();
    let request = UiRequest::SwitchSession {
        id: "sess".to_string(),
    };

    // -- Exec
    apply_selection(&mut runtime, &options(), request, &tx, &location()).await;

    // -- Check
    let SwitchReport::Session(Ok(attached)) = report(&rx)? else {
        return Err("the attach must be answered as the session it made".into());
    };
    assert!(
        attached
            .transcript
            .iter()
            .any(|row| row.contains("╎ the plan")),
        "the attached session's transcript is painted: {:?}",
        attached.transcript
    );
    Ok(())
}

/// WHEN a switch applies nothing, THEN the loop is handed the reason, so the row
/// it paints says why the pick did not take.
#[tokio::test]
async fn test_mode_tty_loop_apply_selection_answers_the_failure_reason() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = SwitchRuntime::default();
    let (tx, rx) = std::sync::mpsc::channel::<SwitchReport>();
    let request = UiRequest::SwitchSession {
        id: "sess-gone".to_string(),
    };

    // -- Exec
    apply_selection(&mut runtime, &options(), request, &tx, &location()).await;

    // -- Check
    assert_eq!(
        report(&rx)?,
        SwitchReport::Session(Err("this session attaches nothing".to_string()))
    );
    Ok(())
}

/// WHEN the loop emits a request that is no switch, THEN nothing is handed back:
/// the loop answered that row itself, and there is no outcome to paint.
#[tokio::test]
async fn test_mode_tty_loop_apply_selection_ignores_a_request_it_does_not_switch() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = SwitchRuntime::default();
    let (tx, rx) = std::sync::mpsc::channel::<SwitchReport>();
    let request = UiRequest::ToggleMcp {
        server: "fs".to_string(),
        enable: true,
    };

    // -- Exec
    apply_selection(&mut runtime, &options(), request, &tx, &location()).await;

    // -- Check
    assert!(
        rx.try_recv().is_err(),
        "a request this mode does not apply leaves no row to paint"
    );
    Ok(())
}

/// WHEN a branch moved under a running session, THEN the re-read posts the status
/// the repository's HEAD names now, so the footer the loop paints after the settle
/// follows the switch without a process restart.
#[tokio::test]
async fn test_mode_tty_loop_refresh_location_posts_the_branch_the_head_names_now() -> Result<()> {
    // -- Setup & Fixtures: a scratch repository on branch-one, and a runtime whose
    // session runs in it.
    let temp = tempfile::TempDir::new()?;
    let repo = temp.path().join("repo");
    init_repo(&repo, "branch-one")?;
    let runtime = TranscriptRuntime::new(Vec::new()).with_caller_cwd(repo.clone());
    let (tx, rx) = std::sync::mpsc::channel::<LoopPosting>();
    let label = Some(repo.to_string_lossy().into_owned());

    // -- Exec: one re-read, an external branch switch, then a second re-read.
    let before = refresh_location(&runtime, &tx).await;
    run_git(&repo, &["checkout", "-b", "branch-two"])?;
    let after = refresh_location(&runtime, &tx).await;

    // -- Check: each re-read posted the status of where the session ran, and the
    // second names the branch the repository has now.
    let status = |branch: &str| {
        LoopPosting::Status(
            LoopStatus::new("test/model", None)
                .with_location(label.clone(), Some(branch.to_string())),
        )
    };
    assert_eq!(posted(&rx)?, status("branch-one"));
    assert_eq!(posted(&rx)?, status("branch-two"));
    assert_eq!(after, SessionLocation::read(Some(repo)));
    assert_ne!(before, after);
    Ok(())
}

/// WHEN the session runs in no working directory, THEN the re-read still posts the
/// facts as read — no branch — and the mode keeps a location with nothing in it.
#[tokio::test]
async fn test_mode_tty_loop_refresh_location_posts_a_session_with_no_working_directory()
-> Result<()> {
    // -- Setup & Fixtures
    let runtime = TranscriptRuntime::new(Vec::new());
    let (tx, rx) = std::sync::mpsc::channel::<LoopPosting>();

    // -- Exec
    let location = refresh_location(&runtime, &tx).await;

    // -- Check
    assert_eq!(
        posted(&rx)?,
        LoopPosting::Status(LoopStatus::new("test/model", None))
    );
    assert_eq!(location, SessionLocation::default());
    Ok(())
}

/// WHEN `/models` is confirmed, THEN the mode posts the fresh catalog read now,
/// then opens the model picker.
#[tokio::test]
async fn test_mode_tty_models_arm_posts_fresh_pool_then_open() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(Vec::new());

    // -- Exec
    let postings = served(&mut runtime, "/models").await?;

    // -- Check
    assert_eq!(
        postings,
        vec![
            LoopPosting::ModelPool(fresh_models()),
            LoopPosting::Open(SelectorKind::Model),
        ],
        "the fresh catalog lands before the picker opens"
    );
    assert!(
        runtime.rewrites.is_empty(),
        "a fresh read costs no turn and no rewrite"
    );
    Ok(())
}

/// WHEN `/agent` is confirmed, THEN the mode posts the rows of the live persona
/// scan, then opens the agent picker.
#[tokio::test]
async fn test_mode_tty_agent_arm_posts_fresh_pool_then_open() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(Vec::new());
    let agents = fresh_agents().iter().map(AgentPickerOption::from).collect();

    // -- Exec
    let postings = served(&mut runtime, "/agent").await?;

    // -- Check
    assert_eq!(
        postings,
        vec![
            LoopPosting::AgentPool(agents),
            LoopPosting::Open(SelectorKind::Agent),
        ],
        "the rescanned personas land before the picker opens"
    );
    Ok(())
}

/// WHEN `/session` is confirmed and the listing succeeds, THEN the mode posts the
/// store's rows, then opens the session picker.
#[tokio::test]
async fn test_mode_tty_session_arm_posts_fresh_pool_then_open() -> Result<()> {
    // -- Setup & Fixtures
    let sessions = vec![SessionInfo {
        id: "sess-9".to_string(),
        message_count: 3,
        last_active: None,
        title: Some("the plan".to_string()),
        agent: None,
    }];
    let mut runtime = TranscriptRuntime::new(Vec::new()).with_sessions(sessions.clone());

    // -- Exec
    let postings = served(&mut runtime, "/session").await?;

    // -- Check
    assert_eq!(
        postings,
        vec![
            LoopPosting::SessionPool(sessions),
            LoopPosting::Open(SelectorKind::Session),
        ],
        "the store's rows land before the picker opens"
    );
    Ok(())
}

/// WHEN `/session`'s listing fails, THEN the mode keeps the pool the loop holds
/// and posts only the open.
#[tokio::test]
async fn test_mode_tty_session_arm_keeps_pool_on_error() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime =
        TranscriptRuntime::new(Vec::new()).with_session_error("the store is unreadable");

    // -- Exec
    let postings = served(&mut runtime, "/session").await?;

    // -- Check
    assert_eq!(
        postings,
        vec![LoopPosting::Open(SelectorKind::Session)],
        "a failed listing posts no pool, so the boot pool stays"
    );
    Ok(())
}

// endregion:    --- Tests
