//! The mode's body: build the surface the frame is painted on, pick the turn the
//! session's sources name, and run it.

use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use agnt_runtime::conversation::contracts::RuntimeAccess;
use agnt_runtime::orchestrator::external::CompletionPrompt;
use agnt_runtime::protocol::contracts::CoreRuntime;
use agnt_runtime::session::management::SessionPersistence;
use agnt_tty::transcript_view::TranscriptView;
use nu_protocol::Value;

use crate::error::{Error, Result};
use crate::mode::log_surface::columns;
use crate::mode::{A2aContext, TaskTerminal, attach_a2a_context_session};

use super::input::{TtyModeOptions, TurnInput};
use super::turn::run_tty_turn;

// region:    --- Functions

/// The TTY mode's body, without the hook runner setup and drain.
pub(crate) async fn run_tty_mode_inner<R, W>(
    runtime: &mut R,
    prompt: Option<String>,
    context: Option<String>,
    options: TtyModeOptions,
    mut a2a: A2aContext,
    writer: W,
) -> Result<Value>
where
    R: CoreRuntime + RuntimeAccess + SessionPersistence,
    W: Write + Send + 'static,
{
    let cancel_flag = Arc::new(AtomicBool::new(false));

    // Build the transcript surface. Core emits domain records on the bus; this
    // function subscribes the view to them and paints the frame at the turn's
    // end. The theme resolves once, here.
    let theme = agnt_render::Theme::from(&options.theme_name.resolve());
    let view = TranscriptView::new(
        writer,
        columns(options.is_terminal),
        options.is_terminal,
        options.ui_policy,
        theme,
    )
    .with_cwd(runtime.cwd());

    // Move the raw A2A channels onto the runtime vocabulary. The call is
    // idempotent, so a context already bridged by the dispatch layer is left
    // as-is. One scheduler turn lets the forwarders move a task the server
    // already queued onto the bridged channels before the drain below.
    a2a.bridge_a2a_channels();
    tokio::task::yield_now().await;

    // The task-cancel channel reaches only the turn that runs for a peer task:
    // a completion and a local prompt have no task a cancel could name.
    let task_cancel_rx = a2a.task_cancel_rx.take();

    // Check for external completion events first (highest priority).
    if let Some(rx) = &mut a2a.external_completion_rx
        && let Ok(completion) = rx.try_recv()
    {
        // One render path: the turn's prompt is the completion's own derivation and
        // the model reads the record through the per-turn context, exactly as
        // the interactive loop dispatches it.
        //
        // A carried record that does not bind to the task the completion names
        // is refused: no turn runs and no row is drawn from it, so the drain
        // falls through to the next source.
        match completion.record() {
            Ok(record) => {
                return run_tty_turn(
                    runtime,
                    view,
                    &cancel_flag,
                    TurnInput {
                        context: completion.payload_json(),
                        prompt: record.prompt_text(),
                        ..TurnInput::default()
                    },
                )
                .await;
            }
            Err(refusal) => log::warn!(
                "refusing A2A completion for task {}: {refusal}",
                completion.task_id
            ),
        }
    }

    // Then check for pending external tasks. The bridge already resolved the
    // context id and built the prompt from it.
    if let Some(rx) = &mut a2a.external_task_rx
        && let Ok(task) = rx.try_recv()
    {
        attach_a2a_context_session(runtime, &task.context_id).await;
        let result = run_tty_turn(
            runtime,
            view,
            &cancel_flag,
            // The turn runs for this peer task, so its spine bracket carries
            // the id the caller holds in hand, and a cancel naming that id
            // stops it.
            TurnInput {
                task_cancel_rx,
                task_id: Some(task.task_id.clone()),
                prompt: task.prompt,
                ..TurnInput::default()
            },
        )
        .await;

        // Write back through the one turn→terminal mapping. A transcript has no
        // spine listener, so the in-hand transition also publishes the row an
        // observer attributes; with no listener there is nothing to consume it
        // twice.
        if let Some(store) = &a2a.task_store {
            TaskTerminal::from_result(&result).write_terminal(
                store,
                runtime.bus_handle().lifecycle(),
                &task.task_id,
            );
        }

        return result;
    }

    let Some(prompt) = prompt else {
        return Err(Error::Custom(
            "No prompt for --mode tty: pass a PROMPT argument or pipe one on stdin".to_string(),
        ));
    };
    run_tty_turn(
        runtime,
        view,
        &cancel_flag,
        TurnInput {
            prompt,
            context,
            ..TurnInput::default()
        },
    )
    .await
}

// endregion: --- Functions
