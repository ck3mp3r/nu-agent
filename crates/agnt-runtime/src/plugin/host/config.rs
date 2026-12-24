//! The `agent-config` bridge: the resolved configuration, read-only.

// region:    --- Modules

use std::path::{Path, PathBuf};
use std::sync::Arc;

use nu_engine::CallExt;
use nu_protocol::engine::{Call, Command, EngineState, Stack};
use nu_protocol::{
    Category, PipelineData, Record, ShellError, Signature, Span, SyntaxShape, Type, Value,
};

use crate::config::{PluginConfig, StoreType};
use crate::plugin::json::value_of;

use super::DisplayContext;
use super::failure;

// endregion: --- Modules

// region:    --- Types

/// The resolved configuration, the display context, and the persona directory,
/// read-only.
#[derive(Clone)]
pub(super) struct AgentConfigDecl {
    pub(super) config: Arc<PluginConfig>,
    /// The viewport width and resolved palette the surface last published.
    pub(super) display: DisplayContext,
    /// The persona directory the `personas` key scans: the session's resolved
    /// `Paths::agents_dir`.
    pub(super) agents_dir: PathBuf,
}

// endregion: --- Types

// region:    --- AgentConfigDecl

impl AgentConfigDecl {
    /// The readable settings, each named by the key a script asks for.
    ///
    /// One record is built for every read, so a field name selects from what
    /// this Decl already answers — it never selects from the config directly.
    fn read(
        &self,
        field: Option<&str>,
        span: Span,
    ) -> core::result::Result<Record, Box<ShellError>> {
        let mut readable = Record::new();
        readable.push("agents", self.agents(span));
        readable.push("personas", self.personas(span));
        readable.push("plugins", self.plugins(span));
        readable.push("theme", optional_text(self.config.theme.as_deref(), span));
        readable.push(
            "a2a-enabled",
            Value::bool(self.config.a2a_enabled.unwrap_or(false), span),
        );
        readable.push("session-store", Value::string(self.store_name(), span));
        readable.push("highlight-languages", self.highlight_languages(span));
        readable.push(
            "terminal-width",
            Value::int(i64::from(self.display.width()), span),
        );
        readable.push("palette", self.palette(span));

        match field {
            None => Ok(readable),
            Some(name) => readable
                .get(name)
                .map(|value| single(name, value.clone()))
                .ok_or_else(|| {
                    failure(
                        span,
                        format!(
                            "`{name}` is not a readable setting; the readable settings are: {}",
                            readable
                                .iter()
                                .map(|(key, _)| key.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                    )
                }),
        }
    }

    /// The agent-persona settings.
    fn agents(&self, span: Span) -> Value {
        let agents = &self.config.agents;
        let mut record = Record::new();
        record.push("planner-enabled", Value::bool(agents.planner_enabled, span));
        record.push("maker-enabled", Value::bool(agents.maker_enabled, span));
        record.push("default", Value::string(agents.default.as_str(), span));
        record.push("fallback", optional_text(agents.fallback.as_deref(), span));
        Value::record(record, span)
    }

    /// The persona slugs the session can spawn: the stem of every `.md` file in
    /// the persona directory, apart from the agent chain file.
    fn personas(&self, span: Span) -> Value {
        Value::list(
            persona_slugs(&self.agents_dir)
                .into_iter()
                .map(|slug| Value::string(slug, span))
                .collect(),
            span,
        )
    }

    /// The `[plugins]` table as written: the plugin directory and the handler
    /// deadline.
    fn plugins(&self, span: Span) -> Value {
        let plugins = &self.config.plugins;
        let mut record = Record::new();
        record.push("path", optional_text(plugins.path.as_deref(), span));
        record.push("exec-timeout", optional_int(plugins.exec_timeout, span));
        Value::record(record, span)
    }

    /// The session store backend the config selects.
    fn store_name(&self) -> &'static str {
        match self
            .config
            .session_store
            .as_ref()
            .map_or(StoreType::Sqlite, |store| store.store_type)
        {
            StoreType::Sqlite => "sqlite",
            StoreType::Memory => "memory",
        }
    }

    /// The palette the surface last published, as the record a plugin reads.
    ///
    /// The surface serializes its palette as JSON and a plugin reads engine data,
    /// so this bridge is the one place the palette crosses between the two shapes.
    /// A palette no surface published is JSON null, which reads as nothing: the
    /// `palette` key keeps its shape before the session's first theme commit.
    fn palette(&self, span: Span) -> Value {
        value_of(&self.display.palette(), span).unwrap_or_else(|| Value::nothing(span))
    }

    /// The languages the transcript renderer highlights, when the config sets
    /// them.
    fn highlight_languages(&self, span: Span) -> Value {
        match &self.config.highlight_languages {
            Some(languages) => Value::list(
                languages
                    .iter()
                    .map(|language| Value::string(language.as_str(), span))
                    .collect(),
                span,
            ),
            None => Value::nothing(span),
        }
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

/// The persona file that is the agent chain, not a persona.
const CHAIN_FILE_STEM: &str = "AGENTS";

/// The persona slugs `agents_dir` holds: the stem of every `.md` file, apart
/// from the agent chain file. A directory that cannot be read answers no
/// persona: the key reports what is on disk, it never fails the read.
fn persona_slugs(agents_dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(agents_dir) else {
        return Vec::new();
    };
    let mut slugs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("md")
            || !path.is_file()
        {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        if stem == CHAIN_FILE_STEM {
            continue;
        }
        slugs.push(stem.to_string());
    }
    slugs.sort();
    slugs
}

/// `text` as engine data, or nothing when the config leaves it unset.
fn optional_text(text: Option<&str>, span: Span) -> Value {
    text.map_or_else(|| Value::nothing(span), |text| Value::string(text, span))
}

/// `number` as engine data, or nothing when the config leaves it unset.
fn optional_int(number: Option<u64>, span: Span) -> Value {
    number
        .and_then(|number| i64::try_from(number).ok())
        .map_or_else(|| Value::nothing(span), |number| Value::int(number, span))
}

/// One setting under its own name.
fn single(name: &str, value: Value) -> Record {
    let mut record = Record::new();
    record.push(name, value);
    record
}

// endregion: --- Support
