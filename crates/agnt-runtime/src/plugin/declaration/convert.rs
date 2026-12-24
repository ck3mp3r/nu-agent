//! The record readers: what the declared record says, field by field.
//!
//! Each reader answers the kernel data the field carries, or the
//! [`DeclarationError`] the manifest cannot use: a missing field where the
//! manifest needs one, and a field of the wrong shape. The record is JSON: the
//! engine converted it once, at extraction, so no reader knows the engine.

use std::str::FromStr;

use agnt_kernel::plugin::{PluginCapability, PluginCommand, PluginTool};
use serde_json::{Map, Value};

use super::check::ensure_command_name;
use super::error::DeclarationError;

// region:    --- Types

/// One declared record, as JSON: the fields a reader reads by name.
pub(super) type Record = Map<String, Value>;

// endregion: --- Types

// region:    --- Support

/// The text `record` declares at `field`.
pub(super) fn declared_text(
    record: &Record,
    field: &'static str,
) -> Result<String, DeclarationError> {
    record
        .get(field)
        .and_then(|value| value.as_str())
        .map(str::to_string)
        .ok_or(DeclarationError::Field {
            field,
            expected: "string",
        })
}

/// The capabilities `record` declares.
pub(super) fn declared_capabilities(
    record: &Record,
) -> Result<Vec<PluginCapability>, DeclarationError> {
    declared_list(record, "capabilities")?
        .iter()
        .map(|item| {
            let name = item.as_str().ok_or(DeclarationError::Field {
                field: "capabilities",
                expected: "list of capability names",
            })?;
            Ok(PluginCapability::from_str(name)?)
        })
        .collect()
}

/// The tools `record` declares.
pub(super) fn declared_tools(record: &Record) -> Result<Vec<PluginTool>, DeclarationError> {
    declared_list(record, "tools")?
        .iter()
        .map(declared_tool)
        .collect()
}

/// The tool `entry` declares.
fn declared_tool(entry: &Value) -> Result<PluginTool, DeclarationError> {
    let record = entry.as_object().ok_or(DeclarationError::Field {
        field: "tools",
        expected: "list of tool records",
    })?;
    let name = declared_text(record, "name")?;
    let description = declared_text(record, "description")?;
    let preview = declared_preview(record)?;
    let redraw = declared_bool(record, "redraw")?;
    let parameters = record
        .get("parameters")
        .cloned()
        .ok_or_else(|| DeclarationError::Parameters { tool: name.clone() })?;
    Ok(PluginTool {
        name,
        description,
        parameters,
        preview,
        redraw,
    })
}

/// The preview command `record` declares, when it declares one.
///
/// A missing `preview` key is the ordinary case: most tools draw no card. The key
/// present with any other shape is a load failure, so a mistyped preview never
/// becomes a tool that silently draws nothing.
fn declared_preview(record: &Record) -> Result<Option<String>, DeclarationError> {
    let Some(entry) = record.get("preview") else {
        return Ok(None);
    };
    entry
        .as_str()
        .map(|command| Some(command.to_string()))
        .ok_or(DeclarationError::Field {
            field: "preview",
            expected: "string",
        })
}

/// The boolean `record` declares at `field`, when it declares one.
///
/// A missing flag is the ordinary case: a tool that declares no `redraw` keeps its
/// preview still, and a plugin written before the flag existed keeps loading. The
/// key present with any other shape is a load failure, so a mistyped opt-in never
/// becomes a tool that silently never redraws.
fn declared_bool(record: &Record, field: &'static str) -> Result<bool, DeclarationError> {
    let Some(entry) = record.get(field) else {
        return Ok(false);
    };
    entry.as_bool().ok_or(DeclarationError::Field {
        field,
        expected: "bool",
    })
}

/// The commands `record` declares.
///
/// A missing `commands` key is the rollout case, not a malformed declaration: a
/// plugin written before commands existed declares none, and it keeps loading. The
/// key present with any other shape is a load failure, so a mistyped command list
/// never becomes a plugin with no commands.
pub(super) fn declared_commands(record: &Record) -> Result<Vec<PluginCommand>, DeclarationError> {
    let Some(entry) = record.get("commands") else {
        return Ok(Vec::new());
    };
    let list = entry.as_array().ok_or(DeclarationError::Field {
        field: "commands",
        expected: "list of command records",
    })?;
    list.iter().map(declared_command).collect()
}

/// The command `entry` declares.
fn declared_command(entry: &Value) -> Result<PluginCommand, DeclarationError> {
    let record = entry.as_object().ok_or(DeclarationError::Field {
        field: "commands",
        expected: "list of command records",
    })?;
    let name = declared_text(record, "name")?;
    ensure_command_name(&name)?;
    Ok(PluginCommand {
        name,
        description: declared_text(record, "description")?,
        instruction: declared_text(record, "instruction")?,
        tools: declared_texts(record, "tools")?,
    })
}

/// The list `record` declares at `field`.
fn declared_list<'a>(
    record: &'a Record,
    field: &'static str,
) -> Result<&'a [Value], DeclarationError> {
    record
        .get(field)
        .and_then(|value| value.as_array().map(Vec::as_slice))
        .ok_or(DeclarationError::Field {
            field,
            expected: "list",
        })
}

/// The texts `record` declares at `field`.
fn declared_texts(record: &Record, field: &'static str) -> Result<Vec<String>, DeclarationError> {
    declared_list(record, field)?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .ok_or(DeclarationError::Field {
                    field,
                    expected: "list of strings",
                })
        })
        .collect()
}

// endregion: --- Support
