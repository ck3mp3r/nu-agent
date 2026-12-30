use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::IntoExecutionError;
use super::edit::EditTool;
use super::glob::GlobTool;
use super::grep::GrepTool;
use super::http::HttpTool;
use super::image_emit::fit_images;
use super::nu::NuTool;
use super::read::ReadTool;
use super::skill::SkillTool;
use super::tree_sitter::{AstTool, GrammarStores, GrammarTool};
use crate::config::{Config, defaults};
use crate::tools::limits::truncate_tool_output_blocks;
use crate::types::ToolDefinition;
use crate::types::ToolResultContent;
use agnt_kernel::bus::{CancelRx, CancelTx, TryRecvError};
use agnt_kernel::{BuiltinKind, ErrorRecord, ToolErrorKind};
use rig::tool::server::ToolServerHandle;
use rig::tool::{DynamicTool, ToolOutput};
use serde_json::Value as JsonValue;

pub trait BuiltinTool: Sized {
    const NAME: &'static str;
    fn execute(
        args: &JsonValue,
        cwd: &Path,
        cancel: &CancelTx,
    ) -> impl std::future::Future<Output = Result<ToolOutput, ErrorRecord>> + Send;

    /// The text this tool's answer presents: the one face the model reads, the
    /// settle record stores, and the replay folds.
    ///
    /// Every builtin result shape is self-describing, so the content alone
    /// decides the face. The default keeps the blocks' own face — each JSON
    /// block serialized, text blocks joined — for every tool that has not named
    /// its shape yet.
    fn model_face(content: &[ToolResultContent]) -> String {
        crate::tools::limits::blocks_face(content).unwrap_or_default()
    }
}

/// Tools whose pre-execution preview needs IO nobody else can do. `EditTool`
/// returns the proposed diff; every other tool's preview is derived from its
/// arguments by the surface, so it keeps the default (`None`).
pub trait Previewable {
    fn preview(args: &JsonValue, cwd: &Path) -> Option<String> {
        let _ = (args, cwd);
        None
    }
}

/// The future one tool call runs, boxed so both registration seams share one
/// output path.
type ToolCallFuture =
    Pin<Box<dyn Future<Output = Result<ToolOutput, ErrorRecord>> + Send + 'static>>;

/// The budgets a registered tool reads at call time: the text byte cap and the
/// three image limits.
///
/// Every holder clones the handle, so a write after registration reaches the
/// next call: the seam loads the value from the handle, never from a copy taken
/// at registration.
#[derive(Clone, Debug)]
pub struct ToolBudget {
    /// Maximum bytes of a tool's model-visible face; `0` disables truncation.
    pub(crate) text_bytes: Arc<AtomicUsize>,
    /// Maximum bytes of an encoded image block; `0` disables the cap.
    pub(crate) image_bytes: Arc<AtomicUsize>,
    /// Maximum edge of an image in pixels; `0` disables the cap.
    pub(crate) image_edge_px: Arc<AtomicUsize>,
    /// Maximum pixel area of an image; `0` disables the cap.
    pub(crate) image_pixels: Arc<AtomicUsize>,
}

// region:    --- ToolBudget: Constructors

impl ToolBudget {
    /// The budget the resolved config names; an unset key takes its default.
    pub(crate) fn from_config(config: &Config) -> Self {
        let budget = Self {
            text_bytes: Arc::new(AtomicUsize::new(
                config
                    .max_tool_result_bytes
                    .unwrap_or(defaults::MAX_TOOL_RESULT_BYTES),
            )),
            image_bytes: Arc::new(AtomicUsize::new(
                config.max_image_bytes.unwrap_or(defaults::MAX_IMAGE_BYTES),
            )),
            image_edge_px: Arc::new(AtomicUsize::new(
                config
                    .max_image_edge_px
                    .unwrap_or(defaults::MAX_IMAGE_EDGE_PX),
            )),
            image_pixels: Arc::new(AtomicUsize::new(
                config
                    .max_image_pixels
                    .unwrap_or(defaults::MAX_IMAGE_PIXELS),
            )),
        };
        log::debug!(
            "tool budget: text_bytes={} image_bytes={} image_edge_px={} image_pixels={}",
            budget.text_bytes.load(Ordering::Relaxed),
            budget.image_bytes.load(Ordering::Relaxed),
            budget.image_edge_px.load(Ordering::Relaxed),
            budget.image_pixels.load(Ordering::Relaxed),
        );
        budget
    }

    /// Set the text byte cap a registered tool reads on its next call.
    pub(crate) fn set_text_bytes(&self, value: usize) {
        self.text_bytes.store(value, Ordering::Relaxed);
    }

    /// The text byte cap in force now.
    pub(crate) fn text_bytes(&self) -> usize {
        self.text_bytes.load(Ordering::Relaxed)
    }
}

// endregion: --- ToolBudget: Constructors

/// Build the dynamic tool a registration seam hands to the tool server.
///
/// `run` is the tool call itself, answering through `answer_blocks`: one text
/// block of the tool's own `model_face` text, then a note per resized or refused
/// image, then the image blocks fitted to the live budget. Mapping a handler
/// result onto the server's output shape — the failure record's own routing,
/// the truncation, the model output — happens once, through
/// [`IntoExecutionError`], for every tool. The cap is loaded from `budget` after
/// the call resolves, so a write to the handle reaches the next call.
fn dynamic_tool_with<F>(
    def: ToolDefinition,
    cwd: PathBuf,
    budget: ToolBudget,
    cancel: &CancelTx,
    run: F,
) -> DynamicTool
where
    F: Fn(JsonValue, PathBuf, CancelTx) -> ToolCallFuture + Send + Sync + 'static,
{
    let name = def.name.clone();
    let description = def.description.clone();
    let parameters = def.parameters.clone();
    let cancel = cancel.clone();
    DynamicTool::new(name, description, parameters, move |args| {
        let cwd = cwd.clone();
        let cancel = cancel.clone();
        let budget = budget.clone();
        let call = run(args, cwd, cancel);
        Box::pin(async move {
            let result = match call.await {
                Ok(result) => result,
                // A handler failure keeps the failure shape: the record's kind
                // selects the rig error kind, its sentence is the message, and
                // its details payload rides the model output face as truncated
                // JSON, so the model sees the same payload it saw before the
                // payload became an error.
                Err(record) => {
                    let max_bytes = budget.text_bytes.load(Ordering::Relaxed);
                    return Err(record.into_execution_error(max_bytes)?);
                }
            };
            let max_bytes = budget.text_bytes.load(Ordering::Relaxed);
            truncate_tool_output_blocks(result.as_content(), max_bytes)
        })
    })
}

pub(crate) fn make_dynamic_tool<T: BuiltinTool>(
    def: ToolDefinition,
    cwd: PathBuf,
    budget: ToolBudget,
    cancel: &CancelTx,
) -> DynamicTool {
    let call_budget = budget.clone();
    dynamic_tool_with(def, cwd, budget, cancel, move |args, cwd, cancel| {
        let budget = call_budget.clone();
        Box::pin(async move {
            let output = T::execute(&args, &cwd, &cancel).await?;
            answer_blocks(
                T::model_face(output.as_content()),
                output.as_content(),
                &budget,
            )
        })
    })
}

/// The tool's answer to the model: one text block of `face`, then a note per
/// resized or refused image, then the image blocks that fit the live budget.
fn answer_blocks(
    face: String,
    content: &[ToolResultContent],
    budget: &ToolBudget,
) -> Result<ToolOutput, ErrorRecord> {
    let fitted = fit_images(content, budget);
    let mut blocks = Vec::with_capacity(1 + fitted.notes.len() + fitted.images.len());
    blocks.push(ToolResultContent::text(face));
    blocks.extend(fitted.notes);
    blocks.extend(fitted.images);
    ToolOutput::content(blocks)
        .map_err(|error| ErrorRecord::new(ToolErrorKind::Other, error.to_string()))
}

/// The stop probe a blocking handler polls from its own thread.
///
/// The probe subscribes when it is built, so a cancel published after the body
/// starts is observed and one published before is not replayed. `stop` answers
/// true from the first cancel on, on every call after it.
pub(crate) struct CancelProbe {
    rx: std::cell::RefCell<CancelRx>,
    stopped: std::cell::Cell<bool>,
}

impl CancelProbe {
    pub(crate) fn new(cancel: &CancelTx) -> Self {
        Self {
            rx: std::cell::RefCell::new(cancel.subscribe()),
            stopped: std::cell::Cell::new(false),
        }
    }

    /// Whether a cancel arrived. The call that reads the event answers true,
    /// and so does every call after it.
    pub(crate) fn stop(&self) -> bool {
        if self.stopped.get() {
            return true;
        }
        // The channel carries cancels only, so a receiver that lagged behind
        // missed a cancel and counts as stopped.
        let arrived = !matches!(
            self.rx.borrow_mut().try_recv(),
            Err(TryRecvError::Empty | TryRecvError::Closed)
        );
        self.stopped.set(arrived);
        arrived
    }
}

/// A tool whose body blocks the thread it runs on, so the seam runs it off the
/// worker's poll and hands it a probe to stop early with.
pub(crate) trait BlockingTool: Sized {
    const NAME: &'static str;

    /// The tool call itself. `stop` answers true once a cancel arrived.
    fn run(args: &JsonValue, cwd: &Path, stop: &CancelProbe) -> Result<ToolOutput, ErrorRecord>;

    /// The text this tool's answer presents: the one face the model reads, the
    /// settle record stores, and the replay folds.
    fn model_face(content: &[ToolResultContent]) -> String {
        crate::tools::limits::blocks_face(content).unwrap_or_default()
    }
}

/// Build the dynamic tool for a blocking handler: each call's body runs on a
/// blocking thread under a probe built for that call alone.
///
/// One probe per call, never one per registration: a probe built at
/// registration replays an old cancel into every later call.
pub(crate) fn make_blocking_tool<T: BlockingTool>(
    def: ToolDefinition,
    cwd: PathBuf,
    budget: ToolBudget,
    cancel: &CancelTx,
) -> DynamicTool {
    let call_budget = budget.clone();
    dynamic_tool_with(def, cwd, budget, cancel, move |args, cwd, cancel| {
        let probe = CancelProbe::new(&cancel);
        let budget = call_budget.clone();
        let handle = tokio::task::spawn_blocking(move || {
            let output = T::run(&args, &cwd, &probe)?;
            answer_blocks(
                T::model_face(output.as_content()),
                output.as_content(),
                &budget,
            )
        });
        Box::pin(async move {
            handle.await.unwrap_or_else(|error| {
                Err(ErrorRecord::new(
                    ToolErrorKind::Other,
                    format!("{} blocked run failed: {error}", T::NAME),
                ))
            })
        })
    })
}

/// Build an AST tool, which runs against the process grammar stores.
///
/// The walk and the grammar load it can trigger block the thread they run on,
/// so each call's body runs on a blocking thread under a probe built for that
/// call alone.
pub(crate) fn make_grammar_tool<T: GrammarTool>(
    def: ToolDefinition,
    cwd: PathBuf,
    budget: ToolBudget,
    cancel: &CancelTx,
    stores: Arc<GrammarStores>,
) -> DynamicTool {
    let call_budget = budget.clone();
    dynamic_tool_with(def, cwd, budget, cancel, move |args, cwd, cancel| {
        let stores = Arc::clone(&stores);
        let probe = CancelProbe::new(&cancel);
        let budget = call_budget.clone();
        let handle = tokio::task::spawn_blocking(move || {
            let output = T::run(&args, &cwd, &probe, &stores)?;
            let face = T::model_face(&args, output.as_content());
            answer_blocks(face, output.as_content(), &budget)
        });
        Box::pin(async move {
            handle.await.unwrap_or_else(|error| {
                Err(ErrorRecord::new(
                    ToolErrorKind::Other,
                    format!("{} blocked run failed: {error}", T::NAME),
                ))
            })
        })
    })
}

pub(crate) async fn register_builtin(
    def: ToolDefinition,
    cwd: PathBuf,
    budget: ToolBudget,
    cancel: &CancelTx,
    grammar_stores: Arc<GrammarStores>,
    tool_server: &ToolServerHandle,
) {
    let kind = match BuiltinKind::from_str(&def.name) {
        Ok(k) => k,
        Err(_) => return,
    };
    let tool = match kind {
        BuiltinKind::Read => make_blocking_tool::<ReadTool>(def, cwd, budget, cancel),
        BuiltinKind::Edit => make_blocking_tool::<EditTool>(def, cwd, budget, cancel),
        BuiltinKind::Skill => make_blocking_tool::<SkillTool>(def, cwd, budget, cancel),
        BuiltinKind::Grep => make_blocking_tool::<GrepTool>(def, cwd, budget, cancel),
        BuiltinKind::Glob => make_blocking_tool::<GlobTool>(def, cwd, budget, cancel),
        BuiltinKind::Http => make_dynamic_tool::<HttpTool>(def, cwd, budget, cancel),
        BuiltinKind::Nu => make_dynamic_tool::<NuTool>(def, cwd, budget, cancel),
        BuiltinKind::Ast => make_grammar_tool::<AstTool>(def, cwd, budget, cancel, grammar_stores),
    };
    tool_server.add_dynamic_tool(tool);
}

#[cfg(test)]
#[path = "../../../test/tools/handler/builtin_tool.rs"]
mod tests;
