//! The render loop's branch-watcher lane: a dead lane never wakes the select,
//! and a live lane refreshes the branch once per watcher signal.

use super::*;

use agnt_runtime::bus::Bus;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use tokio::sync::mpsc;

use crate::interaction::cancel::CancelController;
use crate::interaction::input::TerminalInput;
use crate::interactive::{RENDER_TICK, RenderLoopChannels, run_render_loop};

/// Real-time budget for three render ticks on a parked clock: milliseconds when
/// the loop idles between ticks, and never met when it spins.
const IDLE_ADVANCE_REAL_BUDGET: Duration = Duration::from_millis(500);

/// WHEN no branch watcher lives, THE render loop SHALL idle at its render-tick
/// cadence: no receive is polled on the dead lane, so the runtime goes idle
/// between ticks, and the loop exits cleanly when the terminal channel closes.
#[tokio::test(start_paused = true)]
async fn test_render_loop_idles_at_tick_cadence_without_a_branch_lane() -> Result<()> {
    // -- Setup & Fixtures: a loop whose branch lane carries no sender, with the
    // terminal channel held open for the whole idle window.
    let bus = Bus::default();
    let bus_for_loop = bus.clone();
    let mut coordinator = RuntimeCoordinator::new(120, 30, Some(true));
    let cancel_controller = CancelController::default();
    let (event_tx, _event_rx) = mpsc::channel::<OrchestratorEvent>(64);
    let (terminal_tx, terminal_rx) = mpsc::channel::<TerminalInput>(8);
    let mut terminal = Terminal::new(TestBackend::new(120, 30))
        .map_err(|err| format!("should build the test terminal: {err}"))?;

    let loop_handle = tokio::spawn(async move {
        let mut live = Some(&mut terminal);
        run_render_loop(
            &mut coordinator,
            &cancel_controller,
            event_tx,
            terminal_rx,
            &mut live,
            RenderLoopChannels {
                branch_rx: None,
                theme_persist_tx: None,
                stream: bus_for_loop.stream(),
                narration: bus_for_loop.narration(),
                control: bus_for_loop.control(),
                lifecycle: bus_for_loop.lifecycle(),
                facts: Some(bus_for_loop.facts().subscribe()),
                dispositions: bus_for_loop.dispositions(),
            },
        )
        .await;
        coordinator
    });
    tokio::task::yield_now().await;

    // -- Exec: let three render-tick periods pass on the parked clock. Time
    // only moves while the runtime idles, so a loop spinning on a dead lane
    // never lets the sleep finish.
    let started = std::time::Instant::now();
    tokio::time::sleep(RENDER_TICK * 3).await;
    let elapsed = started.elapsed();

    // -- Check: the advance completed in real time.
    assert!(
        elapsed < IDLE_ADVANCE_REAL_BUDGET,
        "three idle render ticks must complete in real time, took {elapsed:?}"
    );

    // -- Exec: close the terminal channel.
    drop(terminal_tx);
    let coordinator = tokio::time::timeout(Duration::from_secs(1), loop_handle)
        .await
        .map_err(|_| "the loop must exit when the terminal channel closes")?
        .map_err(|err| format!("the loop task must not panic: {err}"))?;

    // -- Check: no branch pass painted a frame, so only the coordinator's own
    // initial frame was painted.
    assert_eq!(
        coordinator.frame_timing().recomposed_frames(),
        1,
        "an idle loop with no branch watcher must paint no frame past the initial one"
    );
    Ok(())
}

/// WHEN the branch lane is live, THEN one watcher signal SHALL yield exactly
/// one refresh pass: the branch label updates and one frame paints.
#[tokio::test]
async fn test_render_loop_refreshes_the_branch_once_per_watcher_signal() -> Result<()> {
    // -- Setup & Fixtures: a repo on branch-one and a coordinator tracking it.
    let temp_dir =
        tempfile::TempDir::new().map_err(|e| format!("failed to create temp dir: {e}"))?;
    let repo = temp_dir.path().join("repo");
    fs::create_dir_all(&repo).map_err(|e| format!("failed to create dir: {e}"))?;
    init_repo_with_branch(&repo, "branch-one")?;

    let bus = Bus::default();
    let bus_for_loop = bus.clone();
    let mut coordinator = RuntimeCoordinator::new(120, 30, Some(true));
    coordinator.set_repo_branch_caller_cwd(Some(repo.clone()));
    assert_eq!(coordinator.repo_branch(), Some("branch-one"));

    let mut terminal = Terminal::new(TestBackend::new(120, 30))
        .map_err(|err| format!("should build the test terminal: {err}"))?;
    {
        // Drain the frame the coordinator starts with, so the count below is
        // the loop's own painting alone.
        let mut live = Some(&mut terminal);
        let _ = coordinator.render_if_needed(&mut live);
    }
    let initial_frames = coordinator.frame_timing().recomposed_frames();

    let cancel_controller = CancelController::default();
    let (event_tx, _event_rx) = mpsc::channel::<OrchestratorEvent>(64);
    let (terminal_tx, terminal_rx) = mpsc::channel::<TerminalInput>(8);
    let (branch_tx, branch_rx) = mpsc::channel::<()>(8);

    let loop_handle = tokio::spawn(async move {
        let mut live = Some(&mut terminal);
        run_render_loop(
            &mut coordinator,
            &cancel_controller,
            event_tx,
            terminal_rx,
            &mut live,
            RenderLoopChannels {
                branch_rx: Some(branch_rx),
                theme_persist_tx: None,
                stream: bus_for_loop.stream(),
                narration: bus_for_loop.narration(),
                control: bus_for_loop.control(),
                lifecycle: bus_for_loop.lifecycle(),
                facts: Some(bus_for_loop.facts().subscribe()),
                dispositions: bus_for_loop.dispositions(),
            },
        )
        .await;
        coordinator
    });
    tokio::task::yield_now().await;

    // -- Exec: the branch switches externally, then one watcher signal lands.
    run_git(&repo, &["checkout", "-b", "branch-two"])?;
    branch_tx
        .send(())
        .await
        .map_err(|_| "should send the branch signal")?;
    tokio::time::sleep(Duration::from_millis(50)).await;

    // -- Exec: close the terminal channel and collect the loop's coordinator.
    drop(terminal_tx);
    let coordinator = tokio::time::timeout(Duration::from_secs(1), loop_handle)
        .await
        .map_err(|_| "the loop must exit when the terminal channel closes")?
        .map_err(|err| format!("the loop task must not panic: {err}"))?;

    // -- Check: the one signal refreshed the label once and painted one frame.
    assert_eq!(
        coordinator.repo_branch(),
        Some("branch-two"),
        "one watcher signal must refresh the branch label"
    );
    assert_eq!(
        coordinator.frame_timing().recomposed_frames(),
        initial_frames + 1,
        "one watcher signal must yield exactly one refresh pass"
    );
    Ok(())
}
