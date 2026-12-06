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
use super::tmux_layout::TmuxLayoutTool;
use super::tmux_pane::TmuxPaneTool;
use super::tmux_session::TmuxSessionTool;
use super::tmux_window::TmuxWindowTool;
use super::tree_sitter::{
    AstNodesTool, AstQueryTool, AstRefsTool, AstTreeTool, GrammarStores, GrammarTool,
};
use crate::tools::limits::truncate_tool_output;
use crate::types::ToolDefinition;
use agnt_kernel::bus::CancelTx;
use agnt_kernel::{BuiltinKind, ErrorRecord};
use rig::tool::server::ToolServerHandle;
use rig::tool::{DynamicTool, ToolExecutionError, ToolOutput};
use serde_json::Value as JsonValue;

pub trait BuiltinTool: Sized {
    const NAME: &'static str;
    fn execute(
        args: &JsonValue,
        cwd: &Path,
        cancel: &CancelTx,
    ) -> impl std::future::Future<Output = Result<JsonValue, ErrorRecord>> + Send;
}

/// Tools whose pre-execution preview needs IO nobody else can do. `EditTool`
/// returns the proposed diff; every other tool's preview is derived from its
/// arguments by the surface, so it keeps the default (`None`).
pub trait Previewable: BuiltinTool {
    fn preview(args: &JsonValue, cwd: &Path) -> Option<String> {
        let _ = (args, cwd);
        None
    }
}

/// The future one tool call runs, boxed so both registration seams share one
/// output path.
type ToolCallFuture =
    Pin<Box<dyn Future<Output = Result<JsonValue, ErrorRecord>> + Send + 'static>>;

/// Build the dynamic tool a registration seam hands to the tool server.
///
/// `run` is the tool call itself. Mapping a handler result onto the server's
/// output shape — the failure record's own routing, the truncation, the model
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
            let json_str = serde_json::to_string(&result).map_err(|e| {
                ToolExecutionError::other(format!("JSON serialization failed: {e}"))
            })?;
            Ok(ToolOutput::text(truncate_tool_output(json_str, max_bytes)))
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
        Box::pin(async move { T::execute(&args, &cwd, &cancel).await })
    })
}

/// Build an AST tool, which runs against the process grammar stores.
fn make_grammar_tool<T: GrammarTool>(
    def: ToolDefinition,
    cwd: PathBuf,
    max_bytes: usize,
    cancel: &CancelTx,
    stores: Arc<GrammarStores>,
) -> DynamicTool {
    dynamic_tool_with(def, cwd, max_bytes, cancel, move |args, cwd, cancel| {
        let stores = Arc::clone(&stores);
        Box::pin(async move { T::run(&args, &cwd, &cancel, &stores).await })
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
        BuiltinKind::Read => make_dynamic_tool::<ReadTool>(def, cwd, max_bytes, cancel),
        BuiltinKind::Edit => make_dynamic_tool::<EditTool>(def, cwd, max_bytes, cancel),
        BuiltinKind::Skill => make_dynamic_tool::<SkillTool>(def, cwd, max_bytes, cancel),
        BuiltinKind::Grep => make_dynamic_tool::<GrepTool>(def, cwd, max_bytes, cancel),
        BuiltinKind::Glob => make_dynamic_tool::<GlobTool>(def, cwd, max_bytes, cancel),
        BuiltinKind::Http => make_dynamic_tool::<HttpTool>(def, cwd, max_bytes, cancel),
        BuiltinKind::Nu => make_dynamic_tool::<NuTool>(def, cwd, max_bytes, cancel),
        BuiltinKind::TmuxSession => {
            make_dynamic_tool::<TmuxSessionTool>(def, cwd, max_bytes, cancel)
        }
        BuiltinKind::TmuxWindow => make_dynamic_tool::<TmuxWindowTool>(def, cwd, max_bytes, cancel),
        BuiltinKind::TmuxPane => make_dynamic_tool::<TmuxPaneTool>(def, cwd, max_bytes, cancel),
        BuiltinKind::TmuxLayout => make_dynamic_tool::<TmuxLayoutTool>(def, cwd, max_bytes, cancel),
        BuiltinKind::AstQuery => {
            make_grammar_tool::<AstQueryTool>(def, cwd, max_bytes, cancel, grammar_stores)
        }
        BuiltinKind::AstNodes => {
            make_grammar_tool::<AstNodesTool>(def, cwd, max_bytes, cancel, grammar_stores)
        }
        BuiltinKind::AstRefs => {
            make_grammar_tool::<AstRefsTool>(def, cwd, max_bytes, cancel, grammar_stores)
        }
        BuiltinKind::AstTree => {
            make_grammar_tool::<AstTreeTool>(def, cwd, max_bytes, cancel, grammar_stores)
        }
        _ => return,
    };
    tool_server.add_dynamic_tool(tool);
}

#[cfg(test)]
#[path = "../../../test/tools/handler/builtin_tool.rs"]
mod tests;
