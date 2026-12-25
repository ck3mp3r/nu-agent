//! The `on_prompt` filter: the ordered handlers that supplement a turn's system
//! prompt, the budget their composed augmentation may fill, and the fail-open
//! step that runs them.
//!
//! A plugin's declared `on_prompt` command is the handler. The engine evaluates
//! it in-process ([`ScriptPromptHandler`]), but the seam itself is language
//! agnostic: a handler reads a [`PromptContext`] and answers one
//! [`Augmentation`], and both are plain data. No engine type appears in the
//! contract, so the filter is driven in tests without an engine.
//!
//! Three rules, each a property of the one owning type ([`PromptFilters`]):
//!
//! - **Ordered.** Handlers run in the order their plugins were declared, and
//!   each one reads what the handlers before it composed.
//! - **Fail-open.** A handler that errors is logged and skipped, and the turn
//!   continues with whatever the other handlers composed.
//! - **Budgeted.** The composed augmentation fills a configurable token budget;
//!   an augmentation that would cross it is cut at it, and no handler after that
//!   one runs.

// region:    --- Modules

use agnt_kernel::plugin::PluginCapability;
use serde_json::{Value, json};

use super::PluginEngine;
use super::engine::EvalClass;

// endregion: --- Modules

// region:    --- Constants

/// The augmentation budget a turn composes under when no configuration source
/// sets one.
///
/// It is a fallback, not the budget: `on_prompt_budget_tokens` in config.toml,
/// `AGENT_ON_PROMPT_BUDGET_TOKENS`, and `--on-prompt-budget-tokens` each set it
/// with higher precedence, in that order.
pub(crate) const ON_PROMPT_BUDGET_TOKENS: u32 = 4096;

/// The characters one budgeted token carries.
///
/// The host budgets in tokens and measures plugin text in characters. Four
/// characters per token is the estimate the rest of the host uses, so the budget
/// a user writes means the same thing here as it does everywhere else.
const CHARS_PER_TOKEN: usize = 4;

// endregion: --- Constants

// region:    --- Types

/// The token budget one turn's augmentation composes under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PromptBudget {
    tokens: u32,
}

/// The turn context a prompt handler reads: the turn's prompt, and the
/// augmentation the handlers before it composed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PromptContext {
    /// The prompt the turn answers.
    pub(crate) prompt: String,
    /// What the earlier handlers composed, in declaration order.
    pub(crate) augmentation: String,
}

/// One handler's contribution to the system prompt: plain data.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Augmentation {
    text: String,
}

/// One declared `on_prompt` handler: the seam's only extension point.
///
/// A handler is a plugin, and a handler that cannot answer is a handler the
/// turn does without: the filter logs and skips it.
pub(crate) trait PromptHandler: Send + Sync {
    /// The augmentation this handler contributes for `context`.
    fn supplement(
        &self,
        context: &PromptContext,
    ) -> impl Future<Output = Result<Augmentation, PromptError>> + Send;
}

/// The session's prompt filters: its `on_prompt` handlers, in the order their
/// plugins were declared.
pub(crate) struct PromptFilters<H> {
    handlers: Vec<H>,
}

/// A handler that did not answer.
#[derive(Debug, thiserror::Error)]
pub(crate) enum PromptError {
    /// The handler's own evaluation failed.
    #[error("the plugin `{plugin}` did not answer its on_prompt handler: {message}")]
    Evaluation {
        /// The plugin whose handler failed.
        plugin: String,
        /// Why the handler did not answer.
        message: String,
    },
    /// The handler answered something that is not text.
    #[error("the plugin `{plugin}` returned an augmentation that is not text")]
    NotText {
        /// The plugin whose handler answered.
        plugin: String,
    },
}

/// One plugin's declared `on_prompt` handler: the script command its session
/// engine evaluates, in-process.
///
/// This is the whole adapter. It names the plugin — for the log line a skipped
/// handler is reported in — and the engine the session already owns. It carries
/// no behavior of its own beyond the script call, so it is built where a plugin
/// is loaded rather than through a constructor.
pub(crate) struct ScriptPromptHandler {
    /// The plugin whose handler this is.
    pub(crate) plugin: String,
    /// The session's engine, the one the handler is evaluated on.
    pub(crate) engine: PluginEngine,
}

/// The session's script-backed prompt filters.
pub(crate) type PluginPromptFilters = PromptFilters<ScriptPromptHandler>;

// endregion: --- Types

// region:    --- PromptBudget

impl PromptBudget {
    /// The budget the resolved configuration sets, or the built-in default when
    /// no source sets one.
    ///
    /// `Some(0)` is a budget of nothing: no handler runs and no augmentation is
    /// composed.
    pub(crate) fn resolve(tokens: Option<u32>) -> Self {
        Self {
            tokens: tokens.unwrap_or(ON_PROMPT_BUDGET_TOKENS),
        }
    }

    /// The characters this budget carries.
    fn chars(self) -> usize {
        self.tokens as usize * CHARS_PER_TOKEN
    }
}

// endregion: --- PromptBudget

// region:    --- PromptContext

impl PromptContext {
    /// The context a turn's first handler reads.
    pub(crate) fn new(prompt: impl Into<String>) -> Self {
        Self {
            prompt: prompt.into(),
            augmentation: String::new(),
        }
    }

    /// Record what `handler` composed, so the handlers after it read it.
    fn record(&mut self, text: &str) {
        if !self.augmentation.is_empty() {
            self.augmentation.push('\n');
        }
        self.augmentation.push_str(text);
    }

    /// The record a script's `on_prompt` command receives.
    ///
    /// The one place the seam's data becomes the engine's argument shape, so the
    /// engine's own types stay on the engine side of the adapter.
    fn script_record(&self) -> Value {
        json!({
            "prompt": self.prompt,
            "augmentation": self.augmentation,
        })
    }
}

// endregion: --- PromptContext

// region:    --- Augmentation

impl Augmentation {
    /// An augmentation of `text`.
    pub(crate) fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }

    /// The augmentation's text, as it is composed into the prompt.
    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    /// Whether this augmentation contributes nothing.
    fn is_empty(&self) -> bool {
        self.text.trim().is_empty()
    }

    /// The augmentation `value` carries, when it carries one.
    ///
    /// A handler that answers nothing contributes nothing; a handler that
    /// answers anything but text did not answer.
    fn from_json(value: &Value) -> Option<Self> {
        match value {
            Value::Null => Some(Self::default()),
            Value::String(text) => Some(Self::new(text.as_str())),
            _ => None,
        }
    }

    /// The first `chars` characters of this augmentation's text.
    ///
    /// Cutting by character, never by byte, keeps a multi-byte character whole.
    fn cut(&self, chars: usize) -> String {
        self.text.chars().take(chars).collect()
    }
}

// endregion: --- Augmentation

// region:    --- PromptFilters

impl<H> PromptFilters<H> {
    /// Filters over `handlers`, in the order their plugins were declared.
    pub(crate) fn new(handlers: impl IntoIterator<Item = H>) -> Self {
        Self {
            handlers: handlers.into_iter().collect(),
        }
    }
}

impl<H> Default for PromptFilters<H> {
    fn default() -> Self {
        Self {
            handlers: Vec::new(),
        }
    }
}

impl<H: PromptHandler> PromptFilters<H> {
    /// Compose the augmentation one turn carries into its system prompt.
    ///
    /// The handlers run in declaration order and each reads what the handlers
    /// before it composed. A handler that errors is logged and skipped, so the
    /// turn continues with the prompt it would have had without it. The composed
    /// text may fill `budget` characters' worth of tokens: an augmentation that
    /// would cross it is cut at it, and the handlers after it do not run.
    pub(crate) async fn compose(&self, prompt: &str, budget: PromptBudget) -> Option<Augmentation> {
        let mut context = PromptContext::new(prompt);
        let mut remaining = budget.chars();

        for handler in &self.handlers {
            if remaining == 0 {
                log::debug!("on_prompt: the budget is spent; the remaining handlers do not run");
                break;
            }
            match handler.supplement(&context).await {
                Ok(augmentation) if augmentation.is_empty() => {}
                Ok(augmentation) => {
                    let admitted = augmentation.cut(remaining);
                    remaining -= admitted.chars().count();
                    context.record(&admitted);
                }
                Err(error) => {
                    log::warn!("on_prompt: the handler was skipped: {error}");
                }
            }
        }

        (!context.augmentation.is_empty()).then(|| Augmentation::new(context.augmentation))
    }
}

// endregion: --- PromptFilters

// region:    --- ScriptPromptHandler

impl PromptHandler for ScriptPromptHandler {
    async fn supplement(&self, context: &PromptContext) -> Result<Augmentation, PromptError> {
        let arguments = json!({ "context": context.script_record() });
        let answer = self
            .engine
            .eval_command(
                PluginCapability::OnPrompt.as_str(),
                arguments,
                EvalClass::Prompt,
            )
            .await
            .map_err(|error| PromptError::Evaluation {
                plugin: self.plugin.clone(),
                message: error.to_string(),
            })?;
        Augmentation::from_json(&answer).ok_or_else(|| PromptError::NotText {
            plugin: self.plugin.clone(),
        })
    }
}

// endregion: --- ScriptPromptHandler

// region:    --- Tests

#[cfg(all(test, feature = "plugin-nu"))]
#[path = "../../test/plugin/on_prompt.rs"]
mod on_prompt_test;

// endregion: --- Tests
