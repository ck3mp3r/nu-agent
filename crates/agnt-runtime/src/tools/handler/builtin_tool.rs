use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::str::FromStr;
use std::sync::Arc;

use super::IntoExecutionError;
use super::edit::EditTool;
use super::glob::GlobTool;
use super::grep::GrepTool;
use super::http::HttpTool;
use super::nu::NuTool;
use super::read::ReadTool;
use super::skill::SkillTool;
use super::tree_sitter::{AstTool, GrammarStores, GrammarTool};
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

/// Build the dynamic tool a registration seam hands to the tool server.
///
/// `run` is the tool call itself, answering with exactly one block: the tool's
/// own `model_face` text. Mapping a handler result onto the server's output
/// shape — the failure record's own routing, the truncation, the model
/// output — happens once, through [`IntoExecutionError`], for every tool.
fn dynamic_tool_with<F>(
    def: ToolDefinition,
    cwd: PathBuf,
    max_bytes: usize,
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
        let call = run(args, cwd, cancel);
        Box::pin(async move {
            let result = match call.await {
                Ok(result) => result,
                // A handler failure keeps the failure shape: the record's kind
                // selects the rig error kind, its sentence is the message, and
                // its details payload rides the model output face as truncated
                // JSON, so the model sees the same payload it saw before the
                // payload became an error.
                Err(record) => return Err(record.into_execution_error(max_bytes)?),
            };
            truncate_tool_output_blocks(result.as_content(), max_bytes)
        })
    })
}

pub fn make_dynamic_tool<T: BuiltinTool>(
    def: ToolDefinition,
    cwd: PathBuf,
    max_bytes: usize,
    cancel: &CancelTx,
) -> DynamicTool {
    dynamic_tool_with(def, cwd, max_bytes, cancel, |args, cwd, cancel| {
        Box::pin(async move {
            let output = T::execute(&args, &cwd, &cancel).await?;
            Ok(ToolOutput::text(T::model_face(output.as_content())))
        })
    })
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
    max_bytes: usize,
    cancel: &CancelTx,
) -> DynamicTool {
    dynamic_tool_with(def, cwd, max_bytes, cancel, |args, cwd, cancel| {
        let probe = CancelProbe::new(&cancel);
        let handle = tokio::task::spawn_blocking(move || {
            T::run(&args, &cwd, &probe)
                .map(|output| ToolOutput::text(T::model_face(output.as_content())))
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
    max_bytes: usize,
    cancel: &CancelTx,
    stores: Arc<GrammarStores>,
) -> DynamicTool {
    dynamic_tool_with(def, cwd, max_bytes, cancel, move |args, cwd, cancel| {
        let stores = Arc::clone(&stores);
        let probe = CancelProbe::new(&cancel);
        let handle = tokio::task::spawn_blocking(move || {
            T::run(&args, &cwd, &probe, &stores)
                .map(|output| ToolOutput::text(T::model_face(&args, output.as_content())))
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

pub async fn register_builtin(
    def: ToolDefinition,
    cwd: PathBuf,
    max_bytes: usize,
    cancel: &CancelTx,
    grammar_stores: Arc<GrammarStores>,
    tool_server: &ToolServerHandle,
) {
    let kind = match BuiltinKind::from_str(&def.name) {
        Ok(k) => k,
        Err(_) => return,
    };
    let tool = match kind {
        BuiltinKind::Read => make_blocking_tool::<ReadTool>(def, cwd, max_bytes, cancel),
        BuiltinKind::Edit => make_blocking_tool::<EditTool>(def, cwd, max_bytes, cancel),
        BuiltinKind::Skill => make_blocking_tool::<SkillTool>(def, cwd, max_bytes, cancel),
        BuiltinKind::Grep => make_blocking_tool::<GrepTool>(def, cwd, max_bytes, cancel),
        BuiltinKind::Glob => make_blocking_tool::<GlobTool>(def, cwd, max_bytes, cancel),
        BuiltinKind::Http => make_dynamic_tool::<HttpTool>(def, cwd, max_bytes, cancel),
        BuiltinKind::Nu => make_dynamic_tool::<NuTool>(def, cwd, max_bytes, cancel),
        BuiltinKind::Ast => {
            make_grammar_tool::<AstTool>(def, cwd, max_bytes, cancel, grammar_stores)
        }
    };
    tool_server.add_dynamic_tool(tool);
}

#[cfg(test)]
#[path = "../../../test/tools/handler/builtin_tool.rs"]
mod tests;
