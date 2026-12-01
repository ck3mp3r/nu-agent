//! The `on_prompt` filter's own contract: the handlers run in declaration order
//! and read what came before them, a failed handler is skipped, and the budget
//! caps the composed augmentation.
//!
//! Every test drives [`PromptFilters`] through its own handler type, so the
//! filter is exercised without an engine: the seam's contract is data in, data
//! out.

// region:    --- Modules

use std::sync::{Arc, Mutex};

use nu_protocol::Signals;

use super::{
    Augmentation, ON_PROMPT_BUDGET_TOKENS, PromptBudget, PromptContext, PromptError, PromptFilters,
    PromptHandler, ScriptPromptHandler,
};
use crate::plugin::{EmbeddedEngine, HostServices};

// endregion: --- Modules

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Test doubles

/// What a test handler answers.
enum Reply {
    /// An augmentation of this text.
    Text(String),
    /// An augmentation that contributes nothing.
    Nothing,
    /// A handler that failed.
    Failed,
}

/// The context one handler read, named by the handler that read it.
struct Read {
    handler: &'static str,
    prompt: String,
    augmentation: String,
}

/// A handler that records the context it read and answers `reply`.
struct RecordingHandler {
    name: &'static str,
    reply: Reply,
    reads: Arc<Mutex<Vec<Read>>>,
}

impl RecordingHandler {
    /// The handlers `replies` names, in order, sharing one record of what they
    /// read.
    fn handlers(
        replies: impl IntoIterator<Item = (&'static str, Reply)>,
    ) -> (Vec<Self>, Arc<Mutex<Vec<Read>>>) {
        let reads = Arc::new(Mutex::new(Vec::new()));
        let handlers = replies
            .into_iter()
            .map(|(name, reply)| Self {
                name,
                reply,
                reads: Arc::clone(&reads),
            })
            .collect();
        (handlers, reads)
    }
}

impl PromptHandler for RecordingHandler {
    async fn supplement(
        &self,
        context: &PromptContext,
    ) -> core::result::Result<Augmentation, PromptError> {
        self.reads
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push(Read {
                handler: self.name,
                prompt: context.prompt.clone(),
                augmentation: context.augmentation.clone(),
            });
        match &self.reply {
            Reply::Text(text) => Ok(Augmentation::new(text.as_str())),
            Reply::Nothing => Ok(Augmentation::default()),
            Reply::Failed => Err(PromptError::Evaluation {
                plugin: self.name.to_string(),
                message: "the journal could not be written".to_string(),
            }),
        }
    }
}

// endregion: --- Test doubles

// region:    --- Tests

/// WHEN several plugins declare an on_prompt handler, THE filter SHALL invoke
/// them in declaration order, and each SHALL read what the handlers before it
/// composed.
#[tokio::test]
async fn test_on_prompt_filters_run_in_declaration_order() -> Result<()> {
    // -- Setup & Fixtures
    let (handlers, reads) = RecordingHandler::handlers([
        ("first", Reply::Text("one".to_string())),
        ("second", Reply::Text("two".to_string())),
        ("third", Reply::Text("three".to_string())),
    ]);
    let filters = PromptFilters::new(handlers);

    // -- Exec
    let composed = filters
        .compose("remember the milk", PromptBudget::resolve(Some(64)))
        .await;

    // -- Check
    let reads = reads.lock().unwrap_or_else(|poison| poison.into_inner());
    let order = reads.iter().map(|read| read.handler).collect::<Vec<_>>();
    assert_eq!(order, vec!["first", "second", "third"]);
    assert_eq!(reads[0].augmentation, "");
    assert_eq!(reads[1].augmentation, "one");
    assert_eq!(reads[2].augmentation, "one\ntwo");
    assert!(
        reads.iter().all(|read| read.prompt == "remember the milk"),
        "every handler must read the turn's prompt"
    );
    assert_eq!(
        composed.map(|augmentation| augmentation.text().to_string()),
        Some("one\ntwo\nthree".to_string())
    );
    Ok(())
}

/// WHEN a handler errors, THE filter SHALL skip it and compose what the other
/// handlers answered: the turn continues with the prompt it would have had
/// without the failed handler.
#[tokio::test]
async fn test_on_prompt_filters_skip_a_failing_handler() -> Result<()> {
    // -- Setup & Fixtures
    let (handlers, reads) = RecordingHandler::handlers([
        ("kept", Reply::Text("kept".to_string())),
        ("failing", Reply::Failed),
        ("also-kept", Reply::Text("also kept".to_string())),
    ]);
    let filters = PromptFilters::new(handlers);

    // -- Exec
    let composed = filters
        .compose("remember the milk", PromptBudget::resolve(Some(64)))
        .await;

    // -- Check
    assert_eq!(
        composed.map(|augmentation| augmentation.text().to_string()),
        Some("kept\nalso kept".to_string()),
        "a failed handler must contribute nothing, and the handlers after it must still run"
    );
    let invoked = reads
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .len();
    assert_eq!(invoked, 3, "the failed handler must not stop the list");
    Ok(())
}

/// WHEN no handler answers anything, THE filter SHALL compose no augmentation
/// at all: the prompt stays what it was.
#[tokio::test]
async fn test_on_prompt_filters_compose_nothing_when_no_handler_answers() -> Result<()> {
    // -- Setup & Fixtures
    let (handlers, _reads) =
        RecordingHandler::handlers([("quiet", Reply::Nothing), ("quiet-too", Reply::Nothing)]);
    let filters = PromptFilters::new(handlers);

    // -- Exec
    let composed = filters
        .compose("remember the milk", PromptBudget::resolve(None))
        .await;

    // -- Check
    assert!(
        composed.is_none(),
        "an augmentation of nothing must not reach the prompt"
    );
    Ok(())
}

/// WHEN the composed augmentation reaches the configured budget, THE filter
/// SHALL cut the augmentation at the budget and stop invoking further handlers.
#[tokio::test]
async fn test_on_prompt_filters_stop_at_the_budget() -> Result<()> {
    // -- Setup & Fixtures
    let flood = "x".repeat(100);
    let (handlers, reads) = RecordingHandler::handlers([
        ("flood", Reply::Text(flood)),
        ("late", Reply::Text("LATE".to_string())),
    ]);
    let filters = PromptFilters::new(handlers);

    // -- Exec
    let composed = filters
        .compose("remember the milk", PromptBudget::resolve(Some(2)))
        .await;

    // -- Check
    let text = composed.ok_or("the flood handler must contribute its admitted text")?;
    assert_eq!(
        text.text().chars().count(),
        8,
        "a two-token budget admits eight characters"
    );
    let invoked = reads
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .len();
    assert_eq!(
        invoked, 1,
        "the handler after the budget was spent must not run"
    );
    Ok(())
}

/// WHEN no configuration source sets the budget, THE filter SHALL compose under
/// the built-in default.
#[test]
fn test_on_prompt_budget_defaults_to_the_builtin() -> Result<()> {
    // -- Setup & Fixtures & Exec & Check
    assert_eq!(ON_PROMPT_BUDGET_TOKENS, 4096);
    assert_eq!(
        PromptBudget::resolve(None),
        PromptBudget::resolve(Some(ON_PROMPT_BUDGET_TOKENS)),
        "an unset budget must resolve to the built-in default"
    );
    assert_ne!(
        PromptBudget::resolve(None),
        PromptBudget::resolve(Some(8)),
        "a configured budget must not resolve to the default"
    );
    Ok(())
}

/// WHEN a plugin declares an on_prompt handler, THE script-backed adapter SHALL
/// call the plugin's `on_prompt` command with the turn context and answer the
/// text the script returned.
#[tokio::test]
async fn test_on_prompt_script_handler_answers_the_script_text() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;
    engine
        .eval_script("def on_prompt [context] { $\"RECALL[($context.prompt)]\" }")
        .await?;
    let handler = ScriptPromptHandler {
        plugin: "recall".to_string(),
        engine,
    };

    // -- Exec
    let augmentation = handler
        .supplement(&PromptContext::new("remember the milk"))
        .await?;

    // -- Check
    assert_eq!(
        augmentation.text(),
        "RECALL[remember the milk]",
        "the handler must answer the text its script computes from the context"
    );
    Ok(())
}

// endregion: --- Tests
