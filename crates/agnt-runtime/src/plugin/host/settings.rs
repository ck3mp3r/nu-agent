//! The readable settings: the resolved configuration a plugin script may read,
//! and nothing else.
//!
//! The nine keys are one list for every script backend. The Nushell
//! `agent-config` Decl converts each entry's JSON to its own value; the Lua
//! `config.get` bridge hands the script the same data as a Lua table. Neither
//! backend reads `PluginConfig` itself, so the two bridges answer one set of
//! settings.
//!
//! Read-only by construction: there is no setter, the config is held behind an
//! `Arc`, and no key names the provider blocks, the vault or the raw
//! `[permissions]` table.

// region:    --- Modules

use std::path::Path;

use serde_json::{Value as JsonValue, json};

use crate::config::{PluginConfig, StoreType};

use super::DisplayContext;

// endregion: --- Modules

// region:    --- Types

/// The readable settings, each under the key a script asks for.
///
/// One value is built for every read, so a field name selects from what this
/// builder already answers — it never selects from the config directly.
pub(crate) struct ReadableSettings {
    entries: Vec<(&'static str, JsonValue)>,
}

// endregion: --- Types

// region:    --- ReadableSettings

impl ReadableSettings {
    /// The readable settings of `config`, the resolved configuration, `display`,
    /// the context the surface keeps current, and `agents_dir`, the session's
    /// resolved persona directory.
    pub(crate) fn new(config: &PluginConfig, display: &DisplayContext, agents_dir: &Path) -> Self {
        Self {
            entries: vec![
                ("agents", agents(config)),
                ("personas", personas(agents_dir)),
                ("plugins", plugins(config)),
                ("theme", optional_text(config.theme.as_deref())),
                (
                    "a2a-enabled",
                    JsonValue::Bool(config.a2a_enabled.unwrap_or(false)),
                ),
                (
                    "session-store",
                    JsonValue::String(store_name(config).to_string()),
                ),
                ("highlight-languages", highlight_languages(config)),
                ("terminal-width", JsonValue::Number(display.width().into())),
                ("palette", display.palette()),
            ],
        }
    }

    /// The read of `field`: that setting alone under its own name, or every
    /// readable setting when `field` is `None`.
    ///
    /// A name that is not one of the readable settings is refused with the
    /// sentence the script reads, which lists the readable keys.
    pub(crate) fn read(
        &self,
        field: Option<&str>,
    ) -> core::result::Result<Vec<(&'static str, JsonValue)>, String> {
        match field {
            None => Ok(self.entries.clone()),
            Some(name) => {
                let (key, value) = self
                    .entries
                    .iter()
                    .find(|(key, _)| *key == name)
                    .ok_or_else(|| {
                        format!(
                            "`{name}` is not a readable setting; the readable settings are: {}",
                            self.keys()
                        )
                    })?;
                Ok(vec![(*key, value.clone())])
            }
        }
    }

    /// The readable keys, in the order the entries are declared.
    fn keys(&self) -> String {
        self.entries
            .iter()
            .map(|(key, _)| *key)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

// endregion: --- ReadableSettings

// region:    --- Support

/// The persona file that is the agent chain, not a persona.
const CHAIN_FILE_STEM: &str = "AGENTS";

/// The agent-persona settings.
fn agents(config: &PluginConfig) -> JsonValue {
    let agents = &config.agents;
    json!({
        "planner-enabled": agents.planner_enabled,
        "maker-enabled": agents.maker_enabled,
        "default": agents.default.as_str(),
        "fallback": agents.fallback.as_deref(),
    })
}

/// The persona slugs the session can spawn.
fn personas(agents_dir: &Path) -> JsonValue {
    JsonValue::Array(
        persona_slugs(agents_dir)
            .into_iter()
            .map(JsonValue::String)
            .collect(),
    )
}

/// The `[plugins]` table as written: the plugin directory and the handler
/// deadline.
fn plugins(config: &PluginConfig) -> JsonValue {
    let plugins = &config.plugins;
    json!({
        "path": plugins.path.as_deref(),
        "exec-timeout": plugins.exec_timeout,
    })
}

/// The session store backend the config selects.
fn store_name(config: &PluginConfig) -> &'static str {
    match config
        .session_store
        .as_ref()
        .map_or(StoreType::Sqlite, |store| store.store_type)
    {
        StoreType::Sqlite => "sqlite",
        StoreType::Memory => "memory",
    }
}

/// The languages the transcript renderer highlights, when the config sets them.
fn highlight_languages(config: &PluginConfig) -> JsonValue {
    match &config.highlight_languages {
        Some(languages) => JsonValue::Array(
            languages
                .iter()
                .map(|language| JsonValue::String(language.clone()))
                .collect(),
        ),
        None => JsonValue::Null,
    }
}

/// `text` as JSON, or JSON null when the config leaves it unset.
fn optional_text(text: Option<&str>) -> JsonValue {
    text.map_or(JsonValue::Null, |text| JsonValue::String(text.to_string()))
}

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

// endregion: --- Support
