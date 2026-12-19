use super::*;

use agnt_runtime::bus::LifecycleEvent;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn branch_resolver_prefers_explicit_caller_repo_over_process_cwd() -> Result<()> {
    let temp_dir =
        tempfile::TempDir::new().map_err(|e| format!("failed to create temp dir: {e}"))?;
    let process_repo = temp_dir.path().join("process-repo");
    let caller_repo = temp_dir.path().join("caller-repo");
    fs::create_dir_all(&process_repo).map_err(|e| format!("failed to create dir: {e}"))?;
    fs::create_dir_all(&caller_repo).map_err(|e| format!("failed to create dir: {e}"))?;
    init_repo_with_branch(&process_repo, "process-branch")?;
    init_repo_with_branch(&caller_repo, "caller-branch")?;

    // The resolver takes the caller repo as a parameter and never reads the
    // process CWD, so passing `caller_repo` must resolve `caller-branch`.
    let resolved = crate::runtime::status::test::resolve_repo_branch_for_test(&caller_repo);

    assert_eq!(resolved.as_deref(), Some("caller-branch"));
    Ok(())
}

#[test]
fn branch_resolver_returns_none_for_non_git_directory() -> Result<()> {
    let temp_dir =
        tempfile::TempDir::new().map_err(|e| format!("failed to create temp dir: {e}"))?;
    let non_git = temp_dir.path().join("plain");
    fs::create_dir_all(&non_git).map_err(|e| format!("failed to create dir: {e}"))?;

    let resolved = crate::runtime::status::test::resolve_repo_branch_for_test(&non_git);
    assert_eq!(resolved, None);
    Ok(())
}

#[test]
fn branch_resolver_uses_detached_head_short_sha_fallback() -> Result<()> {
    let temp_dir =
        tempfile::TempDir::new().map_err(|e| format!("failed to create temp dir: {e}"))?;
    let repo = temp_dir.path().join("repo");
    fs::create_dir_all(&repo).map_err(|e| format!("failed to create dir: {e}"))?;
    init_repo_with_branch(&repo, "feature/detached")?;

    let expected = run_git(&repo, &["rev-parse", "--short=12", "HEAD"])?;
    run_git(&repo, &["checkout", "--detach"])?;

    let resolved = crate::runtime::status::test::resolve_repo_branch_for_test(&repo);
    assert_eq!(resolved.as_deref(), Some(expected.as_str()));
    Ok(())
}

#[test]
fn branch_resolver_is_worktree_safe() -> Result<()> {
    let temp_dir =
        tempfile::TempDir::new().map_err(|e| format!("failed to create temp dir: {e}"))?;
    let repo = temp_dir.path().join("repo");
    let worktree = temp_dir.path().join("repo-wt");
    fs::create_dir_all(&repo).map_err(|e| format!("failed to create dir: {e}"))?;
    init_repo_with_branch(&repo, "mainline")?;

    run_git(&repo, &["branch", "wt-branch"])?;
    run_git(
        &repo,
        &[
            "worktree",
            "add",
            worktree
                .to_str()
                .ok_or("worktree path should be valid UTF-8")?,
            "wt-branch",
        ],
    )?;

    let resolved = crate::runtime::status::test::resolve_repo_branch_for_test(&worktree);
    assert_eq!(resolved.as_deref(), Some("wt-branch"));
    Ok(())
}

#[test]
fn repo_branch_tracker_updates_on_branch_and_detached_transitions() -> Result<()> {
    let temp_dir =
        tempfile::TempDir::new().map_err(|e| format!("failed to create temp dir: {e}"))?;
    let repo = temp_dir.path().join("repo");
    fs::create_dir_all(&repo).map_err(|e| format!("failed to create dir: {e}"))?;
    init_repo_with_branch(&repo, "branch-one")?;

    let mut tracker =
        crate::runtime::status::RepoBranchTracker::from_caller_cwd(Some(repo.clone()));
    assert_eq!(tracker.branch(), Some("branch-one"));

    // The tracker re-reads HEAD from disk on every refresh, so no settle is
    // needed between the external checkout and the refresh.
    run_git(&repo, &["checkout", "-b", "branch-two"])?;
    tracker.refresh();
    assert_eq!(tracker.branch(), Some("branch-two"));

    let expected_detached = run_git(&repo, &["rev-parse", "--short=12", "HEAD"])?;
    run_git(&repo, &["checkout", "--detach"])?;
    tracker.refresh();
    assert_eq!(tracker.branch(), Some(expected_detached.as_str()));
    Ok(())
}

#[tokio::test]
async fn repo_branch_tracker_refreshes_on_render_tick_without_terminal_event() -> Result<()> {
    let temp_dir =
        tempfile::TempDir::new().map_err(|e| format!("failed to create temp dir: {e}"))?;
    let repo = temp_dir.path().join("repo");
    fs::create_dir_all(&repo).map_err(|e| format!("failed to create dir: {e}"))?;
    init_repo_with_branch(&repo, "branch-one")?;

    let mut coordinator = RuntimeCoordinator::new(120, 30, Some(true));
    coordinator.set_repo_branch_caller_cwd(Some(repo.clone()));
    assert_eq!(coordinator.repo_branch(), Some("branch-one"));

    // Switch branch externally, then exercise the render-loop path that the
    // branch watcher triggers: refresh + mark render needed. No terminal event.
    run_git(&repo, &["checkout", "-b", "branch-two"])?;
    coordinator.refresh_repo_branch().await;

    assert_eq!(
        coordinator.repo_branch(),
        Some("branch-two"),
        "branch must update from a git ref change event, without a terminal event"
    );
    Ok(())
}

/// The notify watcher must signal the branch channel when a git ref changes.
///
/// Ignored by default: the notify FSEvents stream startup is host-dependent
/// (measured at ~30 s per watch call on some hosts), which exceeds the unit
/// test budget. The consumer side — a branch-channel signal refreshes the
/// coordinator without a terminal event — is covered by
/// `repo_branch_tracker_refreshes_on_render_tick_without_terminal_event`.
/// Run manually with:
/// `cargo nextest run -p agnt-tui --run-ignored ignored-only -E 'test(~branch_watcher_signals_on_git_checkout)'`
#[tokio::test]
#[ignore = "notify FSEvents stream startup is host-dependent (tens of seconds)"]
async fn branch_watcher_signals_on_git_checkout() -> Result<()> {
    let temp_dir =
        tempfile::TempDir::new().map_err(|e| format!("failed to create temp dir: {e}"))?;
    let repo = temp_dir.path().join("repo");
    fs::create_dir_all(&repo).map_err(|e| format!("failed to create dir: {e}"))?;
    init_repo_with_branch(&repo, "branch-one")?;

    let mut coordinator = RuntimeCoordinator::new(120, 30, Some(true));
    coordinator.set_repo_branch_caller_cwd(Some(repo.clone()));
    let targets = coordinator.repo_branch_watch_targets();
    assert!(!targets.is_empty(), "watcher needs git ref targets");

    let (tx, mut rx) = tokio::sync::mpsc::channel(8);
    let _watcher = crate::runtime::branch_watcher::spawn_branch_watcher(targets, tx)
        .map_err(|e| format!("should spawn branch watcher: {e}"))?;

    // Switch branch externally — the notify watcher should emit a signal.
    run_git(&repo, &["checkout", "-b", "branch-two"])?;

    // Await the watcher signal with a bounded budget: the signal is the event
    // the render loop's branch_rx arm consumes.
    let signalled = tokio::time::timeout(Duration::from_secs(5), rx.recv())
        .await
        .is_ok();
    assert!(signalled, "branch change should emit a watcher signal");

    coordinator.refresh_repo_branch().await;
    assert_eq!(coordinator.repo_branch(), Some("branch-two"));
    Ok(())
}

#[test]
fn repo_branch_tracker_does_not_leak_between_repositories() -> Result<()> {
    let temp_dir =
        tempfile::TempDir::new().map_err(|e| format!("failed to create temp dir: {e}"))?;
    let repo_a = temp_dir.path().join("repo-a");
    let repo_b = temp_dir.path().join("repo-b");
    fs::create_dir_all(&repo_a).map_err(|e| format!("failed to create dir: {e}"))?;
    fs::create_dir_all(&repo_b).map_err(|e| format!("failed to create dir: {e}"))?;
    init_repo_with_branch(&repo_a, "alpha")?;
    init_repo_with_branch(&repo_b, "beta")?;

    let tracker_a = crate::runtime::status::RepoBranchTracker::from_caller_cwd(Some(repo_a));
    let tracker_b = crate::runtime::status::RepoBranchTracker::from_caller_cwd(Some(repo_b));

    assert_eq!(tracker_a.branch(), Some("alpha"));
    assert_eq!(tracker_b.branch(), Some("beta"));
    Ok(())
}

/// WHEN a `TurnCompleted` lifecycle event folds with no watcher signal, THE
/// render loop SHALL refresh the branch label before the next render.
#[tokio::test]
async fn render_loop_refreshes_branch_on_turn_completed_without_watcher() -> Result<()> {
    // -- Setup & Fixtures: a scratch repo on branch-one, tracked by the loop's
    // coordinator; the branch switches externally before the turn ends.
    let temp_dir =
        tempfile::TempDir::new().map_err(|e| format!("failed to create temp dir: {e}"))?;
    let repo = temp_dir.path().join("repo");
    fs::create_dir_all(&repo).map_err(|e| format!("failed to create dir: {e}"))?;
    init_repo_with_branch(&repo, "branch-one")?;

    let mut driver = RenderLoopDriver::new(120, 30);
    driver
        .coordinator_mut()
        .set_repo_branch_caller_cwd(Some(repo.clone()));
    assert_eq!(driver.coordinator().repo_branch(), Some("branch-one"));
    run_git(&repo, &["checkout", "-b", "branch-two"])?;

    // -- Exec: publish the turn-end spine step, then let the loop exit.
    driver
        .advance(&[DriveEvent::Lifecycle(Box::new(spine_turn_completed()))])
        .await?;

    // -- Check: the label reads the new branch without any watcher signal.
    assert_eq!(driver.coordinator().repo_branch(), Some("branch-two"));
    Ok(())
}

/// WHEN a lifecycle event other than `TurnCompleted` folds, THE render loop
/// SHALL run no branch refresh.
#[tokio::test]
async fn render_loop_keeps_branch_label_on_non_turn_lifecycle_event() -> Result<()> {
    // -- Setup & Fixtures: a scratch repo on branch-one, tracked by the loop's
    // coordinator; the branch switches externally before the event lands.
    let temp_dir =
        tempfile::TempDir::new().map_err(|e| format!("failed to create temp dir: {e}"))?;
    let repo = temp_dir.path().join("repo");
    fs::create_dir_all(&repo).map_err(|e| format!("failed to create dir: {e}"))?;
    init_repo_with_branch(&repo, "branch-one")?;

    let mut driver = RenderLoopDriver::new(120, 30);
    driver
        .coordinator_mut()
        .set_repo_branch_caller_cwd(Some(repo.clone()));
    assert_eq!(driver.coordinator().repo_branch(), Some("branch-one"));
    run_git(&repo, &["checkout", "-b", "branch-two"])?;

    // -- Exec: publish a non-turn lifecycle step, then let the loop exit.
    driver
        .advance(&[DriveEvent::Lifecycle(Box::new(
            LifecycleEvent::TurnStarted {
                prompt: "hello".to_string(),
                task_id: None,
            },
        ))])
        .await?;

    // -- Check: the label still reads the pre-turn branch.
    assert_eq!(driver.coordinator().repo_branch(), Some("branch-one"));
    Ok(())
}

/// WHEN the caller ran outside a git repository, THEN the turn-end refresh is a
/// no-op and the loop behavior is unchanged.
#[tokio::test]
async fn render_loop_turn_completed_outside_git_repo_leaves_branch_absent() -> Result<()> {
    // -- Setup & Fixtures: a plain directory with no git repository.
    let temp_dir =
        tempfile::TempDir::new().map_err(|e| format!("failed to create temp dir: {e}"))?;
    let plain = temp_dir.path().join("plain");
    fs::create_dir_all(&plain).map_err(|e| format!("failed to create dir: {e}"))?;

    let mut driver = RenderLoopDriver::new(120, 30);
    driver
        .coordinator_mut()
        .set_repo_branch_caller_cwd(Some(plain));
    assert_eq!(driver.coordinator().repo_branch(), None);

    // -- Exec: publish the turn-end spine step, then let the loop exit.
    driver
        .advance(&[DriveEvent::Lifecycle(Box::new(spine_turn_completed()))])
        .await?;

    // -- Check: the turn-end refresh leaves the label absent.
    assert_eq!(driver.coordinator().repo_branch(), None);
    Ok(())
}
