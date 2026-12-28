use super::*;

use std::ffi::OsString;
use std::path::Path;

use tokio::sync::mpsc::error::TryRecvError;

use crate::protocol::skills::discover_skill_catalog_for_cwd;

// ---------------------------------------------------------------------------
// Skill catalog refresh
// ---------------------------------------------------------------------------

/// Write one skill in the `.agents/skills/<name>/SKILL.md` layout under `cwd`.
fn write_skill(cwd: &Path, name: &str, content: &str) -> Result<()> {
    let dir = cwd.join(".agents/skills").join(name);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("SKILL.md"), content)?;
    Ok(())
}

/// A home root that declares no skills.
///
/// The home half of a skill scan reads the process environment, so the
/// empty-catalog test points it at a directory with no skills behind it and
/// restores the host's own value on drop.
///
/// SAFETY: mutating the environment is unsafe because a concurrent reader of it
/// is undefined behavior. Under nextest every test runs in its own process, so
/// the mutation is isolated by construction. Under plain `cargo test` this is
/// the one guarded test, which is `#[serial]`.
struct HomeGuard {
    previous: Option<OsString>,
}

impl HomeGuard {
    fn set(home: &Path) -> Self {
        let previous = std::env::var_os("HOME");
        // SAFETY: see the type's doc comment.
        unsafe { std::env::set_var("HOME", home) };
        Self { previous }
    }
}

impl Drop for HomeGuard {
    fn drop(&mut self) {
        match self.previous.take() {
            // SAFETY: see the type's doc comment.
            Some(previous) => unsafe { std::env::set_var("HOME", previous) },
            // SAFETY: see the type's doc comment.
            None => unsafe { std::env::remove_var("HOME") },
        }
    }
}

/// WHEN the skill catalog refreshes, THE ui-request stage SHALL answer the hand
/// with the rows a direct scan of the catalog's cwd reports.
#[tokio::test]
async fn test_skill_catalog_refresh_answers_hand() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let cwd = dir.path().join("repo");
    write_skill(
        &cwd,
        "known-skill",
        "---\ndescription: A known skill.\n---\n",
    )?;
    let mut h = Harness::new();
    let p = h.parts();
    p.ctx_state.catalog = PickerCatalog::default().with_cwd(&cwd);
    let (hand_tx, mut hand_rx) = mpsc::channel(4);
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );

    // -- Exec
    p.stage
        .handle_incoming(
            UiRequest::RefreshSkillCatalog {
                reply: Some(hand_tx),
            },
            &mut ctx,
        )
        .await;

    // -- Check
    let answer = hand_rx
        .try_recv()
        .map_err(|_| "the skill catalog must answer on its reply hand")?;
    let rows = answer.map_err(|e| format!("a skill catalog refresh answers Ok: {e}"))?;
    assert_eq!(
        rows,
        discover_skill_catalog_for_cwd(&cwd),
        "the hand carries the direct scan's rows"
    );
    assert!(
        recv_command(p.worker_rx).is_none(),
        "a skill catalog refresh must send no worker command"
    );
    Ok(())
}

/// WHEN the reply hand is absent, THE ui-request stage SHALL publish nothing
/// and SHALL dispatch nothing.
#[tokio::test]
async fn test_skill_catalog_refresh_drops_null_hand() -> Result<()> {
    // -- Setup & Fixtures
    let mut h = Harness::new();
    let p = h.parts();
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );

    // -- Exec
    p.stage
        .handle_incoming(UiRequest::RefreshSkillCatalog { reply: None }, &mut ctx)
        .await;

    // -- Check
    assert!(
        recv_command(p.worker_rx).is_none(),
        "a handless refresh sends no worker command"
    );
    assert!(
        recv_blocking(p.blocking_rx).is_none(),
        "a handless refresh answers nothing on the blocking lane"
    );
    assert!(
        recv_concurrent(p.concurrent_rx).is_none(),
        "a handless refresh answers nothing on the concurrent lane"
    );
    assert!(
        take_warnings(p.narration_rx).is_empty(),
        "a handless refresh publishes nothing"
    );
    Ok(())
}

/// THE UiRequest::kind function SHALL name the skill catalog refresh.
#[test]
fn test_ui_request_skill_catalog_kind_label() {
    let label = UiRequest::RefreshSkillCatalog { reply: None }.kind();
    assert_eq!(label, "skill catalog refresh");
}

/// WHEN the cwd declares no skills, THE ui-request stage SHALL send `Ok(vec![])`:
/// an empty catalog is a value, never an error.
#[tokio::test]
#[serial_test::serial]
async fn test_skill_catalog_refresh_empty_catalog() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let cwd = dir.path().join("repo");
    std::fs::create_dir_all(&cwd)?;
    let _home = HomeGuard::set(&dir.path().join("home-without-skills"));
    let mut h = Harness::new();
    let p = h.parts();
    p.ctx_state.catalog = PickerCatalog::default().with_cwd(&cwd);
    let (hand_tx, mut hand_rx) = mpsc::channel(4);
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );

    // -- Exec
    p.stage
        .handle_incoming(
            UiRequest::RefreshSkillCatalog {
                reply: Some(hand_tx),
            },
            &mut ctx,
        )
        .await;

    // -- Check
    let answer = hand_rx
        .try_recv()
        .map_err(|_| "the skill catalog must answer on its reply hand")?;
    assert_eq!(
        answer,
        Ok(Vec::new()),
        "an empty catalog is a value, never an error"
    );
    Ok(())
}

/// WHEN a skill file is added to the cwd chain after a refresh, THE next
/// refresh SHALL list it: every scan reads the disk again.
#[tokio::test]
async fn test_skill_catalog_refresh_sees_added_skill() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let cwd = dir.path().join("repo");
    write_skill(&cwd, "first-skill", "---\ndescription: First.\n---\n")?;
    let mut h = Harness::new();
    let p = h.parts();
    p.ctx_state.catalog = PickerCatalog::default().with_cwd(&cwd);
    let (first_tx, mut first_rx) = mpsc::channel(4);
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );

    // -- Exec: a refresh before the new skill exists on disk.
    p.stage
        .handle_incoming(
            UiRequest::RefreshSkillCatalog {
                reply: Some(first_tx),
            },
            &mut ctx,
        )
        .await;
    let first = first_rx
        .try_recv()
        .map_err(|_| "the first refresh must answer on its reply hand")?
        .map_err(|e| format!("the first refresh answers Ok: {e}"))?;
    assert!(
        first.iter().any(|skill| skill.name == "first-skill"),
        "the seeded skill is listed: {first:?}"
    );

    // -- Exec: the skill lands, and a second refresh reads the disk again.
    write_skill(&cwd, "added-later", "---\ndescription: Added later.\n---\n")?;
    let (second_tx, mut second_rx) = mpsc::channel(4);
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );
    p.stage
        .handle_incoming(
            UiRequest::RefreshSkillCatalog {
                reply: Some(second_tx),
            },
            &mut ctx,
        )
        .await;

    // -- Check
    let second = second_rx
        .try_recv()
        .map_err(|_| "the second refresh must answer on its reply hand")?
        .map_err(|e| format!("the second refresh answers Ok: {e}"))?;
    assert!(
        second.iter().any(|skill| skill.name == "added-later"),
        "the added skill is listed by the next refresh: {second:?}"
    );
    assert_eq!(
        second.len(),
        first.len() + 1,
        "the fresh scan lists exactly one row more"
    );
    Ok(())
}

/// WHEN quit abandons a skill catalog refresh, THEN the abandonment SHALL map it
/// to `None`: the hand never carries rows and no warning substitutes a
/// response.
#[tokio::test]
async fn test_abandonment_sends_no_substitute_for_a_skill_catalog_refresh() -> Result<()> {
    // -- Setup & Fixtures
    let mut h = Harness::new();
    let p = h.parts();
    let (hand_tx, mut hand_rx) = mpsc::channel(4);
    p.stage
        .pending_concurrent
        .push(UiRequest::RefreshSkillCatalog {
            reply: Some(hand_tx),
        });
    let mut ctx = make_ctx(
        p.worker_tx,
        p.blocking_tx,
        p.concurrent_tx,
        p.bus,
        p.ctx_state,
    );

    // -- Exec
    p.stage.abandon_unanswered(&mut ctx).await;

    // -- Check
    assert_eq!(
        hand_rx.try_recv().err(),
        Some(TryRecvError::Disconnected),
        "the hand stays empty: no rows and its sender is dropped"
    );
    let substitute = recv_blocking(p.blocking_rx).is_some()
        || recv_concurrent(p.concurrent_rx).is_some()
        || !take_warnings(p.narration_rx).is_empty();
    assert!(!substitute, "no substitute response and no warning lands");
    Ok(())
}
