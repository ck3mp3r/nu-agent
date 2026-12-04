//! A completion whose carried record does not bind to it.
//!
//! The row the surface draws and the payload the model reads are both derived
//! from the completion's carried task. A snapshot that names another task makes
//! both unattributable, so the loop refuses it: no row, no turn.

use super::*;

use agnt_kernel::SessionRecord;

/// WHEN a completion carries a record naming another task, THEN the loop SHALL
/// draw no row and start no turn for it, and SHALL still dispatch the next
/// completion it holds.
#[tokio::test]
async fn test_completion_naming_another_task_draws_no_row_and_no_turn() -> Result<()> {
    // -- Setup & Fixtures
    let mut rig = CompletionRig::build(true, false);
    // The record names another task than the one the completion names: a
    // snapshot spliced from two tasks, which no reader downstream could tell
    // from a real one.
    let mut spliced = external_completion("task-9");
    spliced.task.id = "task-8".to_string();
    rig.send_completion(spliced).await?;
    rig.expect_no_turn("a busy worker must buffer the completion")
        .await?;

    // -- Exec: the idle loop reaches the refused entry, then the bound one.
    rig.become_idle().await?;
    rig.expect_no_turn("a spliced completion must start no turn")
        .await?;
    rig.send_completion(external_completion("task-9")).await?;
    let dispatched = rig
        .recv_execute_turn("the completion behind the refused one")
        .await?;

    // -- Check: the refused snapshot left no row behind, and the loop still
    // dispatches what it holds.
    assert_eq!(
        dispatched,
        (completion_line("task-9"), None),
        "the bound completion still runs, unattributed"
    );
    let rows: Vec<String> = rig
        .records()
        .iter()
        .filter_map(|record| match record {
            SessionRecord::A2aTask(record) => Some(record.task.id.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        rows,
        vec!["task-9".to_string()],
        "one row, drawn from the bound completion only"
    );

    rig.become_idle().await?;
    rig.quit().await
}
