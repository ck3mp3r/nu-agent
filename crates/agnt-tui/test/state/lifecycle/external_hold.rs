use super::*;

use crate::interaction::cancel::CancelController;
use crate::test_support::deliver_outbound;
use agnt_runtime::bus::LifecycleEvent;
use agnt_runtime::orchestrator::events::OrchestratorEvent;
use agnt_runtime::protocol::events::{InferenceId, InferenceRecord};

/// WHEN a turn the surface never submitted is running and a typed follow-up is
/// queued, THE take SHALL hold the follow-up until that turn ends.
///
/// The external turn's only trace on the surface is its lock: the loop owns the
/// dispatch, so `active_prompt_id` stays `None` and the guard the queue consults
/// on its own never sees it.
#[test]
fn test_state_lifecycle_take_next_prompt_holds_follow_up_on_externally_owned_turn() -> Result<()> {
    // -- Setup & Fixtures: a peer's row, the turn it started, and a follow-up.
    let mut state = AppState::default();
    enqueue_external(&mut state, "task-1", "external one");
    let started = SessionRecord::Inference(InferenceRecord::Started {
        inference: InferenceId::mint(),
    });
    fold_record(&mut state, &started);
    assert!(state.input_locked);
    assert_eq!(active_prompt_id(&state), None);
    state.enqueue_prompt("follow-up".to_string());
    let controller = CancelController::default();

    // -- Exec
    let events = deliver_outbound(&mut state, &controller);

    // -- Check: nothing is submitted and no row lands past the external one.
    let submitted: Vec<&str> = events
        .iter()
        .filter_map(|event| match event {
            OrchestratorEvent::PromptSubmitted { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(submitted.is_empty());
    assert_eq!(user_rows(&state), vec!["external one"]);
    assert_eq!(pending_prompt_ids(&state), vec![1]);

    // -- Setup & Fixtures: the external turn ends, so the release clears the
    // lock and leaves no active prompt behind.
    let completed = LifecycleEvent::TurnCompleted {
        task_id: None,
        duration_ms: 0,
    };
    reduce(&mut state, RenderInput::Lifecycle(&completed), None);
    assert!(!state.input_locked);
    assert_eq!(active_prompt_id(&state), None);

    // -- Exec
    let released = deliver_outbound(&mut state, &controller);

    // -- Check: the held follow-up is submitted once, with its row.
    let released_texts: Vec<&str> = released
        .iter()
        .filter_map(|event| match event {
            OrchestratorEvent::PromptSubmitted { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(released_texts, vec!["follow-up"]);
    assert_eq!(user_rows(&state), vec!["external one", "follow-up"]);
    Ok(())
}

/// WHILE a turn the surface never submitted runs, WHEN a command is submitted,
/// THE delivery SHALL carry it on the command lane at once.
///
/// A command owns no turn: it queues its effect and names the deferral, so the
/// lock that holds prose must not hold it.
#[test]
fn test_state_lifecycle_command_lane_delivers_while_input_locked() -> Result<()> {
    // -- Setup & Fixtures: the same external turn, and a command behind it.
    let mut state = AppState::default();
    enqueue_external(&mut state, "task-1", "external one");
    let started = SessionRecord::Inference(InferenceRecord::Started {
        inference: InferenceId::mint(),
    });
    fold_record(&mut state, &started);
    assert!(state.input_locked);
    state.enqueue_immediate_submission("/new".to_string());
    let controller = CancelController::default();

    // -- Exec
    let events = deliver_outbound(&mut state, &controller);

    // -- Check: the command leaves on its own lane, and no row is pushed.
    let commands: Vec<&str> = events
        .iter()
        .filter_map(|event| match event {
            OrchestratorEvent::CommandSubmitted { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(commands, vec!["/new"]);
    let prompts: Vec<&str> = events
        .iter()
        .filter_map(|event| match event {
            OrchestratorEvent::PromptSubmitted { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(prompts.is_empty());
    assert_eq!(user_rows(&state), vec!["external one"]);
    Ok(())
}
