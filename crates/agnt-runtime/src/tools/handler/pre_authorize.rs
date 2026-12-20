use agnt_kernel::BuiltinKind;
use serde_json::{Map as JsonMap, Value as JsonValue};

use crate::tools::authz::AskContext;

use super::builtin_tool::Previewable;
use super::edit::EditTool;

#[derive(Debug, Clone, Default)]
pub struct PreAuthorizeOutput {
    pub ask_context: AskContext,
    /// The preview content the producer computes at gate time: the `nu` command
    /// the call will run, or the edit diff planned against the file on disk. The
    /// surface derives how to draw it, never what it says.
    pub preview: Option<String>,
}

/// Build the pre-execution preview for a builtin tool: the `nu` command the call
/// will run, or the edit diff planned against the target file. No writes, no
/// process spawn. `Some` means the gate has a card for this call, and `preview`
/// carries its content — the one datum a surface would otherwise have to read out
/// of the call's own arguments.
pub(crate) fn pre_authorize_fs_tool(
    kind: Option<BuiltinKind>,
    arguments: &JsonMap<String, JsonValue>,
    cwd: &std::path::Path,
) -> Option<PreAuthorizeOutput> {
    let kind = kind?;
    // `Previewable::preview` takes the arguments as a `JsonValue`.
    let args = JsonValue::Object(arguments.clone());
    // The card's content, computed here for every kind that has one: an `edit`
    // with no plan to show, and a `nu` call with no non-empty command, have no
    // card at all (`?` answers `None` for both).
    let preview = match kind {
        BuiltinKind::Edit => EditTool::preview(&args, cwd)?,
        BuiltinKind::Nu => nu_command(arguments)?,
        BuiltinKind::Read
        | BuiltinKind::Skill
        | BuiltinKind::Http
        | BuiltinKind::Grep
        | BuiltinKind::Glob
        | BuiltinKind::Ast => return None,
    };

    Some(PreAuthorizeOutput {
        ask_context: AskContext {
            preview: Some(preview.clone()),
            shows_preview: true,
        },
        preview: Some(preview),
    })
}

/// The card a builtin call's raw arguments form, for a surface that holds the
/// arguments as text.
///
/// A surface that is not the interactive gate never has a parsed value in hand:
/// the completion path carries the arguments as the string the model sent. This
/// is that door. The classification and the parse stay here, where the JSON
/// already lives, and both doors end in `pre_authorize_fs_tool` — so a surface
/// cannot drift from the gate's answer.
///
/// `None` when the name is not a builtin, the arguments are not a JSON object, or
/// the arguments form no card. Nothing is written and no process is spawned.
pub fn pre_authorize_from_call_arguments(
    tool_name: &str,
    arguments: &str,
    cwd: &std::path::Path,
) -> Option<PreAuthorizeOutput> {
    let kind = tool_name.parse::<BuiltinKind>().ok()?;
    let parsed: JsonValue = serde_json::from_str(arguments).ok()?;
    pre_authorize_fs_tool(Some(kind), parsed.as_object()?, cwd)
}

/// The command a `nu` call will run, when its arguments name a non-empty one.
///
/// The command is the card: the producer reads it here, at gate time, and a
/// replay reads it again from the stored arguments, so the drawer derives
/// nothing from the call's arguments.
pub(crate) fn nu_command(arguments: &JsonMap<String, JsonValue>) -> Option<String> {
    arguments
        .get("command")
        .and_then(JsonValue::as_str)
        .filter(|command| !command.is_empty())
        .map(str::to_string)
}

#[cfg(test)]
#[path = "../../../test/tools/handler/pre_authorize.rs"]
mod tests;
