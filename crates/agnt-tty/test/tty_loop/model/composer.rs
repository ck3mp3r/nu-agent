//! The prompt line: typing, submit, the queue a running turn drains, the
//! history walk, and the keys that stop the loop.

use crate::tty_loop::effect::Effect;
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::status::LoopStatus;
use crate::tty_loop::test::support::{key, model, run_turn, transcript, turn_failed, type_text};

use agnt_kernel::PromptStamps;

use super::support::typed;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the prompt line takes characters, THEN the draft holds them and the
/// cursor follows, and no effect leaves the loop.
#[test]
fn test_model_composer_typing_builds_the_draft() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();

    // -- Exec
    type_text(&mut model, "hi");
    key(&mut model, LoopKey::Left);
    let effect = key(&mut model, LoopKey::Char('!'));

    // -- Check
    assert_eq!(model.composer().draft(), "h!i");
    assert_eq!(
        model.composer().cursor(),
        2,
        "the cursor sits after the insert"
    );
    assert_eq!(effect, Effect::None);
    Ok(())
}

/// WHEN the draft is submitted while unlocked, THEN it becomes the turn's prompt
/// and the line locks, so the next submit queues instead of running.
#[test]
fn test_model_composer_submit_runs_a_turn_and_locks() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("what is this?");

    // -- Exec
    let effect = key(&mut model, LoopKey::Enter);
    type_text(&mut model, "and this?");
    let queued = key(&mut model, LoopKey::Enter);

    // -- Check
    assert_eq!(effect, run_turn("what is this?"));
    assert_eq!(model.composer().draft(), "");
    assert!(model.composer().locked(), "the turn owns the line now");
    assert_eq!(queued, Effect::None, "a locked submit queues");
    assert_eq!(
        model
            .composer()
            .queue()
            .map(|(text, _)| text)
            .collect::<Vec<_>>(),
        vec!["and this?"],
        "the queue is the prompt the user typed, in order"
    );
    Ok(())
}

/// WHEN a prompt is typed while a turn runs and the turn settles, THEN the queue
/// drains into the next turn without another key.
#[test]
fn test_model_composer_queues_while_locked_and_drains_on_settle() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("first");
    key(&mut model, LoopKey::Enter);
    type_text(&mut model, "second");
    let queued = key(&mut model, LoopKey::Enter);
    let waiting = model.composer().queue().count();

    // -- Exec
    let drained = model.update(transcript(&["a row"]));

    // -- Check
    assert_eq!(
        queued,
        Effect::None,
        "a locked Enter queues, it does not run"
    );
    assert_eq!(waiting, 1, "the second prompt waits");
    assert_eq!(drained, run_turn("second"));
    assert!(
        model.composer().locked(),
        "the drained prompt locks the line"
    );
    Ok(())
}

/// WHEN Alt-Enter or Shift-Enter arrives, THEN the input takes a newline and no turn
/// runs; Enter alone still submits (`usage.md:976`).
#[test]
fn test_model_composer_newline_keys_insert_a_line_break() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("one");

    // -- Exec
    let alt = key(&mut model, LoopKey::AltEnter);
    type_text(&mut model, "two");
    let shift = key(&mut model, LoopKey::ShiftEnter);

    // -- Check
    assert_eq!(alt, Effect::None, "a newline runs no turn");
    assert_eq!(shift, Effect::None, "a newline runs no turn");
    assert_eq!(model.composer().draft(), "one\ntwo\n");
    assert!(!model.composer().locked(), "the line is still the user's");
    Ok(())
}

/// WHEN several prompts wait behind a turn, THEN its settle drains the whole stack
/// as ONE submission (`usage.md:977`, `:980`).
#[test]
fn test_model_composer_drains_the_queue_as_one_submission() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("first");
    key(&mut model, LoopKey::Enter);
    for text in ["second", "third"] {
        type_text(&mut model, text);
        key(&mut model, LoopKey::Enter);
    }

    // -- Exec
    let drained = model.update(transcript(&["a row"]));

    // -- Check
    assert_eq!(
        drained,
        run_turn("second\nthird"),
        "the stack leaves as one turn"
    );
    assert_eq!(
        model.composer().queue().count(),
        0,
        "the whole stack leaves together"
    );
    Ok(())
}

/// WHEN a prompt is queued under one identity pair and the session moves to
/// another before the turn settles, THEN the drained request SHALL carry the pair
/// its accept knew, never the pair that reads it.
#[test]
fn test_model_composer_queue_carries_the_facts_its_accept_knew() -> Result<()> {
    // -- Setup & Fixtures: one pair runs the turn the queued prompt waits behind.
    let mut model = model();
    model.update(LoopMsg::Status(LoopStatus::new(
        "first/model",
        Some("first-agent".to_string()),
    )));
    type_text(&mut model, "first");
    key(&mut model, LoopKey::Enter);
    type_text(&mut model, "queued");
    key(&mut model, LoopKey::Enter);
    let accepted = PromptStamps {
        millis: None,
        model: Some("first/model".to_string()),
        agent: Some("first-agent".to_string()),
    };
    model.update(LoopMsg::Status(LoopStatus::new(
        "second/model",
        Some("second-agent".to_string()),
    )));

    // -- Exec
    let drained = model.update(transcript(&["a row"]));

    // -- Check: the request names the accept's pair, the loop holds another.
    let Effect::RunTurn(request) = drained else {
        return Err(format!("the drained prompt must start a turn, got {drained:?}").into());
    };
    assert_eq!(request.prompt, "queued");
    assert_eq!(
        request.stamps, accepted,
        "the drained prompt names the pair its accept knew"
    );
    assert_ne!(
        request.stamps,
        model.status().stamps(),
        "and not the pair the session runs as by the time it dispatches"
    );
    Ok(())
}

/// WHEN a prompt is queued, THEN the queue's own read carries the pair its accept
/// knew: the row a repaint draws names the session that took the submission.
#[test]
fn test_model_composer_queued_row_keeps_the_facts_of_its_accept() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    model.update(LoopMsg::Status(LoopStatus::new(
        "first/model",
        Some("first-agent".to_string()),
    )));
    type_text(&mut model, "first");
    key(&mut model, LoopKey::Enter);
    type_text(&mut model, "queued");
    key(&mut model, LoopKey::Enter);

    // -- Exec: the session moves while the prompt still waits.
    model.update(LoopMsg::Status(LoopStatus::new(
        "second/model",
        Some("second-agent".to_string()),
    )));
    let queued: Vec<PromptStamps> = model
        .composer()
        .queue()
        .map(|(_, stamps)| stamps.clone())
        .collect();

    // -- Check
    assert_eq!(
        queued,
        vec![PromptStamps {
            millis: None,
            model: Some("first/model".to_string()),
            agent: Some("first-agent".to_string()),
        }],
        "the waiting row keeps the pair its accept knew"
    );
    Ok(())
}

/// WHEN a bracketed paste arrives while a turn runs, THEN it is dropped: the
/// characters a locked turn takes are the ones the user types (`usage.md:978`).
#[test]
fn test_model_composer_drops_a_paste_while_locked() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("first");
    key(&mut model, LoopKey::Enter);

    // -- Exec
    let effect = model.update(LoopMsg::Paste("pasted".to_string()));

    // -- Check
    assert_eq!(effect, Effect::None, "a paste asks for no action");
    assert_eq!(
        model.composer().draft(),
        "",
        "a locked turn takes no pasted text"
    );
    assert_eq!(model.composer().queue().count(), 0, "and queues nothing");
    Ok(())
}

/// WHEN a turn ends without a settle, THEN the line unlocks and the queue drains
/// exactly as a settled turn drains it.
#[test]
fn test_model_composer_unlocks_on_a_failed_turn() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("first");
    key(&mut model, LoopKey::Enter);

    // -- Exec
    let effect = model.update(turn_failed("the provider refused"));

    // -- Check
    assert_eq!(effect, Effect::None);
    assert!(!model.composer().locked(), "a failed turn frees the line");
    Ok(())
}

/// WHEN the history is walked, THEN the draft takes the previous submission and
/// the walk past the newest entry leaves an empty line.
#[test]
fn test_model_composer_walks_the_history() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("one");
    key(&mut model, LoopKey::Enter);
    model.update(transcript(&[]));
    type_text(&mut model, "two");
    key(&mut model, LoopKey::Enter);
    model.update(transcript(&[]));

    // -- Exec
    key(&mut model, LoopKey::Up);
    let previous = model.composer().draft().to_string();
    key(&mut model, LoopKey::Down);

    // -- Check
    assert_eq!(previous, "two");
    assert_eq!(
        model.composer().draft(),
        "",
        "past the newest entry is empty"
    );
    Ok(())
}

/// WHEN the loop is told it does not run a confirmed command, THEN the prompt
/// line keeps its lock and its queue: only a turn's settle drains them.
#[test]
fn test_model_unrun_command_leaves_the_running_turn_alone() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("first");
    key(&mut model, LoopKey::Enter);
    type_text(&mut model, "second");
    key(&mut model, LoopKey::Enter);

    // -- Exec
    let effect = model.update(LoopMsg::CommandUnrun("/help".to_string()));

    // -- Check
    assert_eq!(effect, Effect::None, "the row asks for no action");
    assert!(model.composer().locked(), "the turn still owns the line");
    assert_eq!(
        model.composer().queue().count(),
        1,
        "the queue is not drained"
    );
    Ok(())
}
