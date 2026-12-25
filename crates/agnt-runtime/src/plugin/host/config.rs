//! The `agent-config` bridge: the resolved configuration, read-only.
//!
//! The settings themselves are [`ReadableSettings`]'s: this Decl is the Nushell
//! face over them, converting each entry's JSON to engine data.

// region:    --- Modules

use nu_engine::CallExt;
use nu_protocol::engine::{Call, Command, EngineState, Stack};
use nu_protocol::{
    Category, PipelineData, Record, ShellError, Signature, Span, SyntaxShape, Type, Value,
};

use crate::plugin::json::value_of;

use super::HostServices;
use super::failure;

// endregion: --- Modules

// region:    --- Types

/// The resolved configuration, the display context, and the persona directory,
/// read-only.
#[derive(Clone)]
pub(super) struct AgentConfigDecl {
    /// The host services the readable settings are built from.
    pub(super) services: HostServices,
}

// endregion: --- Types

// region:    --- AgentConfigDecl

impl AgentConfigDecl {
    /// The readable settings, each named by the key a script asks for.
    fn read(
        &self,
        field: Option<&str>,
        span: Span,
    ) -> core::result::Result<Record, Box<ShellError>> {
        let readable = self.services.readable_settings();
        let entries = readable
            .read(field)
            .map_err(|message| failure(span, message))?;
        let mut record = Record::new();
        for (key, value) in entries {
            record.push(key, setting_value(&value, span));
        }
        Ok(record)
    }
}

impl Command for AgentConfigDecl {
    fn name(&self) -> &str {
        "agent-config"
    }

    fn signature(&self) -> Signature {
        Signature::build("agent-config")
            .optional(
                "field",
                SyntaxShape::String,
                "The setting to read: agents, personas, plugins, theme, a2a-enabled, session-store, highlight-languages, terminal-width or palette.",
            )
            .input_output_types(vec![(Type::Nothing, Type::Any)])
            .category(Category::Experimental)
    }

    fn description(&self) -> &str {
        "Read the host's resolved plugin configuration. Read-only."
    }

    fn run(
        &self,
        engine_state: &EngineState,
        stack: &mut Stack,
        call: &Call,
        _input: PipelineData,
    ) -> Result<PipelineData, ShellError> {
        let field: Option<String> = call.opt(engine_state, stack, 0)?;
        let settings = self
            .read(field.as_deref(), call.head)
            .map_err(|error| *error)?;
        Ok(PipelineData::Value(
            Value::record(settings, call.head),
            None,
        ))
    }
}

// endregion: --- AgentConfigDecl

// region:    --- Support

/// `value` as engine data at `span`.
///
/// A readable setting is JSON, and every JSON value has an engine form, so a
/// value with no form reads as nothing rather than failing the whole read.
fn setting_value(value: &serde_json::Value, span: Span) -> Value {
    value_of(value, span).unwrap_or_else(|| Value::nothing(span))
}

// endregion: --- Support
