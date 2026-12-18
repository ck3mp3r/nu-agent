//! The loop's own state and the two helpers its select arms share: the pending
//! transcript rewrites, the reasons it records for rejected external work, and
//! the optional-channel await.

use std::sync::Arc;

use tokio::sync::mpsc;

use agnt_kernel::CompactionSource;

use crate::orchestrator::external::ExternalTaskStore;

/// Reason recorded on a task rejected because the user cancelled.
pub(crate) const CANCELLED_BY_USER_REASON: &str = "Cancelled by user";

/// Reason recorded on a task rejected or failed because the worker was busy.
pub(crate) const WORKER_BUSY_REASON: &str = "Worker busy: another turn is already running";

/// The transcript rewrites the loop holds for the worker: a manual compaction
/// and an uncompaction, each with the source that asked for it.
///
/// The two share the compaction-active slot, so at most one runs at a time and
/// a quit is deferred for both. Each slot holds one request: a newer request
/// replaces the queued one.
#[derive(Debug, Default)]
pub(crate) struct PendingRewrites {
    /// The compaction waiting for the worker.
    pub(crate) compaction: Option<CompactionSource>,
    /// The uncompaction waiting for the worker.
    pub(crate) uncompaction: Option<CompactionSource>,
}

/// Await the next value from an optional channel, or never complete when the
/// channel is absent. Returns `None` when the channel is present but closed.
pub(crate) async fn recv_or_pending<T>(rx: &mut Option<mpsc::Receiver<T>>) -> Option<T> {
    match rx {
        Some(rx) => rx.recv().await,
        None => std::future::pending().await,
    }
}

/// Reject an external task through the configured store.
///
/// The task's caller already transitioned it to a running state, so leaving it
/// untouched would strand that caller. When no store is present the task is
/// logged and dropped. A store failure is logged and reported, so its caller can
/// keep the loop running.
pub(crate) fn reject_external_task<E: ExternalTaskStore>(
    task_id: &str,
    store: Option<&Arc<E>>,
    reason: &str,
) -> Result<(), String> {
    let Some(store) = store else {
        log::warn!(
            "external task {task_id} cannot run ({reason}); no external task store to reject it"
        );
        return Ok(());
    };
    if let Err(e) = store.reject_task(task_id, reason) {
        log::warn!("failed to reject external task {task_id}: {e}");
        return Err(e);
    }
    Ok(())
}
