//! ACP filesystem tools that route through the client's `fs/*` capabilities.
//!
//! When the ACP client advertises `fs.readTextFile`, the session runtime
//! registers these tools instead of the local-filesystem built-ins, so every
//! read reaches the editor's buffer rather than the agent's disk.

// region:    --- Modules

use std::path::{Path, PathBuf};

use agent_client_protocol::v1::schema::{ReadTextFileRequest, SessionId, WriteTextFileRequest};
use agent_client_protocol::{Client, v1::ConnectionTo};
use agnt_runtime::tools::fs::core::{
    EditMatchMode, EditOccurrence, EditOperation, EditPlan, plan_create_from_content,
    plan_search_replace_from_content, split_lines_preserving_terminators, version_token,
};
use agnt_runtime::tools::handler::edit::{EditToolMode, parse_edit_mode};
use agnt_runtime::tools::handler::resolve_fs_path;
use agnt_runtime::tools::limits::truncate_tool_output;
use agnt_runtime::types::{DynamicTool, ToolDefinition, ToolExecutionError, ToolOutput};

// endregion: --- Modules

// region:    --- Types

/// Arguments of the ACP `read` tool. Mirrors the standard read tool's schema.
#[derive(Debug, serde::Deserialize)]
struct ReadArgs {
    path: String,
    #[serde(default)]
    offset: Option<usize>,
    #[serde(default)]
    limit: Option<usize>,
}

/// Arguments of the ACP `edit` tool. Mirrors the standard edit tool's schema.
#[derive(Debug, serde::Deserialize)]
struct EditArgs {
    path: String,
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    expected_version: Option<String>,
    operation: EditOperationArgs,
}

/// The `operation` object of the ACP `edit` tool arguments.
#[derive(Debug, serde::Deserialize)]
struct EditOperationArgs {
    #[serde(default, rename = "type")]
    operation_type: Option<String>,
    #[serde(default)]
    search: Option<String>,
    #[serde(default)]
    replacement: Option<String>,
    #[serde(default)]
    match_mode: Option<String>,
    #[serde(default)]
    occurrence: Option<String>,
    #[serde(default)]
    content: Option<String>,
}

/// A validated edit operation, resolved from [`EditOperationArgs`].
enum ResolvedEditOperation {
    SearchReplace(EditOperation),
    Create { content: String },
}

// endregion: --- Types

// region:    --- Public Functions

/// Build the ACP `read` tool: a [`DynamicTool`] that reads through the client's
/// `fs/read_text_file` capability instead of the local filesystem.
///
/// The tool keeps the standard read tool's name, description, and parameters,
/// so the model cannot tell the two apart. The returned JSON has the same shape
/// as [`agnt_runtime::tools::handler::read::ReadTool`]: `path`, `content`,
/// `total_lines`, `offset`, `limit`, and `version`.
pub fn make_acp_read_tool(
    def: ToolDefinition,
    cwd: PathBuf,
    max_bytes: usize,
    connection: ConnectionTo<Client>,
    session_id: String,
) -> DynamicTool {
    let name = def.name.clone();
    let description = def.description.clone();
    let parameters = def.parameters.clone();
    DynamicTool::new(name, description, parameters, move |args| {
        let cwd = cwd.clone();
        let connection = connection.clone();
        let session_id = session_id.clone();
        Box::pin(async move {
            let args: ReadArgs = serde_json::from_value(args).map_err(|e| {
                ToolExecutionError::invalid_args(format!("Invalid read arguments: {e}"))
            })?;

            if args.offset == Some(0) {
                return Err(ToolExecutionError::invalid_args(
                    "Invalid read arguments: offset must be 1 or greater (line numbers are 1-based); omit offset to start at the first line",
                ));
            }

            let resolved_path = resolve_fs_path(&args.path, &cwd);
            log::info!(
                "ACP read tool: path={} resolved={}",
                args.path,
                resolved_path.display()
            );
            let request = ReadTextFileRequest::new(SessionId::new(session_id), resolved_path);
            let response = ConnectionTo::<Client>::send_request(&connection, request)
                .block_task()
                .await
                .map_err(|e| {
                    log::warn!("ACP read tool: fs/read_text_file failed: {e}");
                    ToolExecutionError::other(format!("read failed: {e}"))
                })?;
            log::info!("ACP read tool: got {} bytes", response.content.len());

            let content = response.content;
            let total_lines = split_lines_preserving_terminators(&content).len();
            let version = version_token(&content);
            let start = args.offset.unwrap_or(1).saturating_sub(1);
            let sliced = match (args.offset, args.limit) {
                (Some(_), Some(limit)) => split_lines_preserving_terminators(&content)
                    .into_iter()
                    .skip(start)
                    .take(limit)
                    .collect::<String>(),
                (Some(_), None) => split_lines_preserving_terminators(&content)
                    .into_iter()
                    .skip(start)
                    .collect::<String>(),
                (None, Some(limit)) => split_lines_preserving_terminators(&content)
                    .into_iter()
                    .take(limit)
                    .collect::<String>(),
                (None, None) => content.clone(),
            };

            let result = serde_json::json!({
                "path": args.path,
                "content": sliced,
                "total_lines": total_lines,
                "offset": args.offset,
                "limit": args.limit,
                "version": version,
            });
            let json_str = serde_json::to_string(&result).map_err(|e| {
                ToolExecutionError::other(format!("JSON serialization failed: {e}"))
            })?;
            Ok(ToolOutput::text(truncate_tool_output(json_str, max_bytes)))
        })
    })
}

/// Build the ACP `edit` tool: a [`DynamicTool`] that reads and writes through
/// the client's `fs/read_text_file` and `fs/write_text_file` capabilities
/// instead of the local filesystem.
///
/// The tool keeps the standard edit tool's name, description, and parameters,
/// so the model cannot tell the two apart. The answer is the plan owner's own
/// contract — [`agnt_runtime::tools::fs::core::EditPlan::contract_response`] — so
/// the JSON carries the standard edit tool's field shape: `path`, `mode`,
/// `proposal_id`, `applied`, `would_change`, `diff`, `stats`, `diagnostics`,
/// `changed`, `replacements`, `wrote`, `noop`, `conflict`, `expected_version`,
/// `previous_version`, and `new_version`.
pub fn make_acp_edit_tool(
    def: ToolDefinition,
    cwd: PathBuf,
    max_bytes: usize,
    connection: ConnectionTo<Client>,
    session_id: String,
) -> DynamicTool {
    let name = def.name.clone();
    let description = def.description.clone();
    let parameters = def.parameters.clone();
    DynamicTool::new(name, description, parameters, move |args| {
        let cwd = cwd.clone();
        let connection = connection.clone();
        let session_id = session_id.clone();
        Box::pin(async move {
            let args: EditArgs = serde_json::from_value(args).map_err(|e| {
                ToolExecutionError::invalid_args(format!("Invalid edit arguments: {e}"))
            })?;

            let mode = parse_edit_mode(args.mode.as_deref())
                .map_err(|e| ToolExecutionError::invalid_args(e.message))?;
            let mode_str = match mode {
                EditToolMode::Preview => "preview",
                EditToolMode::Apply => "apply",
            };

            let operation = resolve_edit_operation(&args.operation)?;
            if matches!(operation, ResolvedEditOperation::SearchReplace(_))
                && args.expected_version.is_some()
            {
                return Err(ToolExecutionError::invalid_args(
                    "expected_version applies only to operation.type = 'range'",
                ));
            }
            let resolved_path = resolve_fs_path(&args.path, &cwd);
            log::info!("ACP edit tool: path={} mode={}", args.path, mode_str);

            let plan =
                plan_client_edit(&connection, &session_id, &resolved_path, operation).await?;

            let applied = if mode == EditToolMode::Apply && !plan.conflict && plan.would_change {
                write_client_file(&connection, &session_id, &resolved_path, &plan.new_content)
                    .await?;
                true
            } else {
                false
            };

            let result = plan.contract_response(&args.path, mode, applied, None);
            let json_str = serde_json::to_string(&result).map_err(|e| {
                ToolExecutionError::other(format!("JSON serialization failed: {e}"))
            })?;
            Ok(ToolOutput::text(truncate_tool_output(json_str, max_bytes)))
        })
    })
}

// endregion: --- Public Functions

// region:    --- Support

/// Resolve the `operation` object into a validated edit operation.
fn resolve_edit_operation(
    operation: &EditOperationArgs,
) -> Result<ResolvedEditOperation, ToolExecutionError> {
    let op_type = operation
        .operation_type
        .as_deref()
        .unwrap_or("search_replace");
    match op_type {
        "create" => {
            let content = operation.content.clone().ok_or_else(|| {
                ToolExecutionError::invalid_args(
                    "Invalid edit arguments: missing field `operation.content` for create operation",
                )
            })?;
            Ok(ResolvedEditOperation::Create { content })
        }
        "search_replace" => {
            let search = operation.search.clone().ok_or_else(|| {
                ToolExecutionError::invalid_args(
                    "Invalid edit arguments: missing field `operation.search` for search_replace operation",
                )
            })?;
            let replacement = operation.replacement.clone().ok_or_else(|| {
                ToolExecutionError::invalid_args(
                    "Invalid edit arguments: missing field `operation.replacement` for search_replace operation",
                )
            })?;
            let match_mode = match operation.match_mode.as_deref().unwrap_or("literal") {
                "literal" => EditMatchMode::Literal,
                "regex" => EditMatchMode::Regex,
                other => {
                    return Err(ToolExecutionError::invalid_args(format!(
                        "Invalid edit.match_mode '{other}': expected 'literal' or 'regex'"
                    )));
                }
            };
            let occurrence = match operation.occurrence.as_deref().unwrap_or("first") {
                "first" => EditOccurrence::First,
                "all" => EditOccurrence::All,
                other => {
                    return Err(ToolExecutionError::invalid_args(format!(
                        "Invalid edit.occurrence '{other}': expected 'first' or 'all'"
                    )));
                }
            };
            Ok(ResolvedEditOperation::SearchReplace(EditOperation {
                search,
                replacement,
                match_mode,
                occurrence,
            }))
        }
        other => Err(ToolExecutionError::invalid_args(format!(
            "Invalid edit.operation.type '{other}': expected 'search_replace' or 'create'"
        ))),
    }
}

/// Plan the edit against the buffer the client hands back: a search-replace
/// reads the file it edits, a create reads only to learn whether the path is
/// already there.
async fn plan_client_edit(
    connection: &ConnectionTo<Client>,
    session_id: &str,
    resolved_path: &Path,
    operation: ResolvedEditOperation,
) -> Result<EditPlan, ToolExecutionError> {
    match operation {
        ResolvedEditOperation::SearchReplace(op) => {
            let content = read_client_file(connection, session_id, resolved_path).await?;
            plan_search_replace_from_content(&content, &op)
                .map_err(|e| ToolExecutionError::invalid_args(format!("edit failed: {e}")))
        }
        ResolvedEditOperation::Create { content } => {
            let existing = read_client_file(connection, session_id, resolved_path)
                .await
                .ok();
            Ok(plan_create_from_content(&content, existing))
        }
    }
}

/// Read `path` through the client's `fs/read_text_file` capability.
async fn read_client_file(
    connection: &ConnectionTo<Client>,
    session_id: &str,
    path: &Path,
) -> Result<String, ToolExecutionError> {
    let request = ReadTextFileRequest::new(SessionId::new(session_id), path);
    let response = ConnectionTo::<Client>::send_request(connection, request)
        .block_task()
        .await
        .map_err(|e| {
            log::warn!(
                "ACP fs/read_text_file failed: path={} err={}",
                path.display(),
                e
            );
            ToolExecutionError::other(format!("read failed: {e}"))
        })?;
    log::info!(
        "ACP fs/read_text_file ok: path={} bytes={}",
        path.display(),
        response.content.len()
    );
    Ok(response.content)
}

/// Write `content` to `path` through the client's `fs/write_text_file` capability.
async fn write_client_file(
    connection: &ConnectionTo<Client>,
    session_id: &str,
    path: &Path,
    content: &str,
) -> Result<(), ToolExecutionError> {
    let request = WriteTextFileRequest::new(SessionId::new(session_id), path, content);
    ConnectionTo::<Client>::send_request(connection, request)
        .block_task()
        .await
        .map_err(|e| {
            log::warn!(
                "ACP fs/write_text_file failed: path={} err={}",
                path.display(),
                e
            );
            ToolExecutionError::other(format!("write failed: {e}"))
        })?;
    log::info!(
        "ACP fs/write_text_file ok: path={} bytes={}",
        path.display(),
        content.len()
    );
    Ok(())
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../test/fs_tools.rs"]
mod fs_tools_test;

// endregion: --- Tests
