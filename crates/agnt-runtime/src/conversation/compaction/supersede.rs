//! The between-runs splice: the side-call's summary becomes the conversation's
//! summary, written after pass one's save and before pass two's load.
//!
//! rig's runner loads the conversation before each run and saves it once the run
//! succeeds, so a splice made during a run is wiped by that run's own save. The
//! only window in which a summary can land is between the two runs: the store
//! then holds pass one's exchange, and pass two loads what this module wrote.

use std::sync::Arc;

use agnt_kernel::bus::LifecycleEvent;
use agnt_kernel::{CompactionRecord, SessionRecord};

use crate::bus::{LifecycleTx, Stream};
use crate::hook::chain::Supersede;
use crate::types::{Message, UserContent};

// region:    --- Types

/// What the splice did with the summary.
#[derive(Debug)]
pub(crate) enum Landed {
    /// The summary is in the conversation and the store holds it. `messages` is
    /// the log's length after the write: the length the next pass starts from.
    Summary { text: String, messages: usize },
    /// The summary could not be landed; nothing was inserted.
    Rejected(String),
}

// endregion: --- Types

// region:    --- Functions

/// Land the side-call's summary in `store` under `log`: splice the summary in and
/// save.
///
/// Every outcome is published on the record stream and the lifecycle spine, so a
/// surface sees the compaction finish even though it ran in the turn executor:
/// `Completed` when the summary landed, `Failed` when it could not.
///
/// A cancelled turn calls nothing here: it gets no second run, so no summary is
/// spliced for it.
pub(crate) async fn land(
    supersede: Supersede,
    store: Arc<dyn rig_memory::Store>,
    log: String,
    stream: &Stream,
    lifecycle: &LifecycleTx,
) -> Landed {
    let source = supersede.source();
    let spliced = crate::session::blocking::on_pool(move || splice(&*store, &log, supersede)).await;
    let landed = match spliced {
        Ok(Ok(landed)) => landed,
        Ok(Err(message)) => Landed::Rejected(message),
        Err(e) => Landed::Rejected(format!("Compaction splice error: {e}")),
    };
    match &landed {
        Landed::Summary { text: summary, .. } => {
            let _ = stream.publish(SessionRecord::Compaction(CompactionRecord::Completed {
                source: Some(source),
                summary: summary.clone(),
            }));
            let _ = lifecycle.publish(LifecycleEvent::CompactionCompleted {
                source,
                summary: summary.clone(),
            });
        }
        Landed::Rejected(message) => {
            let _ = stream.publish(SessionRecord::Compaction(CompactionRecord::Failed {
                source,
                message: message.clone(),
            }));
            let _ = lifecycle.publish(LifecycleEvent::CompactionFailed {
                source,
                message: message.clone(),
            });
        }
    }
    landed
}

// endregion: --- Functions

// region:    --- Support

/// Load the conversation, put the summary in place of the messages it replaced,
/// and save.
///
/// The side-call asked for the summary on its own, so no entry in the stored
/// conversation holds it: the write here is the only place it enters the
/// history.
///
/// `apply_summary` recognizes the messages it read by their own allocations, so
/// the replacement set is re-read here, from the conversation this write holds:
/// `prepare_compaction_at` cuts the same prefix (the side-call summarized the
/// first `replaces.len()` messages) and refuses the splice when the conversation
/// no longer keeps from there.
///
/// The cut drops by one when the side-call's prefix ends on the turn's prompt:
/// an overflowed side-call was handed the conversation with that prompt appended
/// and was told to summarize it too, and a pass that failed never saved the
/// prompt. Any other store shorter than the prefix is another writer's, and the
/// splice is refused.
fn splice(
    store: &dyn rig_memory::Store,
    log: &str,
    supersede: Supersede,
) -> Result<Landed, String> {
    let mut conversation =
        rig_memory::load(store, log).map_err(|e| format!("Compaction load error: {e}"))?;
    let held = conversation.messages().len();
    let replaces = supersede.replaces();
    let unsaved_prompt = replaces.len() == held + 1
        && replaces
            .last()
            .is_some_and(|message| is_turn_start(message));
    let cut = if unsaved_prompt { held } else { replaces.len() };
    let preparation = rig_memory::prepare_compaction_at(&conversation, cut)
        .ok_or_else(|| "Compaction summary could not be spliced in".to_string())?;
    let text = supersede.reply().to_owned();
    let mut state = supersede.state().clone();
    state.summary = text.clone();
    rig_memory::apply_summary(&mut conversation, &preparation.replaces, &state)
        .ok_or_else(|| "Compaction summary could not be spliced in".to_string())?;
    rig_memory::save(store, log, &mut conversation)
        .map_err(|e| format!("Compaction save error: {e}"))?;
    // The save leaves nothing unsaved, so this is the length the store now holds
    // and the length the next pass starts from.
    Ok(Landed::Summary {
        text,
        messages: conversation.messages().len(),
    })
}

// endregion: --- Support

// region:    --- Functions

/// Drop the stored copy of `prompt` from `store`, before the run that sends it.
///
/// The splice keeps the turn's prompt where pass one's run saved it, and pass
/// two sends that same prompt: the next run would load the conversation with
/// the prompt at its end and append it again, opening the post-compaction
/// context with the same request twice.
///
/// Nothing is removed when the store holds no such message: an overflowed
/// side-call summarized the prompt with the rest, so none is left to drop.
///
/// Answers the length the store holds after the write: the length the next pass
/// starts from.
pub(crate) async fn drop_kept_prompt(
    store: Arc<dyn rig_memory::Store>,
    log: String,
    prompt: Message,
) -> Result<usize, String> {
    let dropped = crate::session::blocking::on_pool(move || -> Result<usize, String> {
        let mut conversation =
            rig_memory::load(&*store, &log).map_err(|e| format!("Compaction load error: {e}"))?;
        if let Some(at) = kept_prompt_at(conversation.messages(), &prompt) {
            conversation.splice(at..=at, [], rig_memory::summary_author());
            rig_memory::save(&*store, &log, &mut conversation)
                .map_err(|e| format!("Compaction save error: {e}"))?;
        }
        Ok(conversation.messages().len())
    })
    .await;
    dropped.map_err(|e| e.to_string())?
}

// endregion: --- Functions

// region:    --- Support

/// The index of the last stored message that is `prompt`: a user message that
/// is no tool result.
fn kept_prompt_at(messages: &[Arc<Message>], prompt: &Message) -> Option<usize> {
    messages
        .iter()
        .enumerate()
        .filter(|(_, message)| is_turn_start(message) && message.as_ref() == prompt)
        .map(|(at, _)| at)
        .next_back()
}

/// Whether `message` starts a turn: a user message that is no tool result.
fn is_turn_start(message: &Message) -> bool {
    let Message::User { content } = message else {
        return false;
    };
    !content
        .iter()
        .any(|item| matches!(item, UserContent::ToolResult(_)))
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/conversation/compaction/supersede.rs"]
mod supersede_test;

// endregion: --- Tests
