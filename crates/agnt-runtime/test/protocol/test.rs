//! Protocol test suite.
//!
//! The suite is split into topical sub-files. Shared imports and the helper
//! re-exports live here; each sub-file pulls them in with `use super::*;`.

// region:    --- Modules

#[path = "test/agents.rs"]
mod agents;

#[path = "notice_lane.rs"]
mod notice_lane;

#[path = "test/fuzzy.rs"]
mod fuzzy;

#[path = "test/skills.rs"]
mod skills;

#[path = "test/slash.rs"]
mod slash;

// endregion: --- Modules

// The monolith resolved `super::<item>` against `crate::protocol`.
// Sub-files now resolve `super::` against this module root, so the shared
// imports are re-exported here.
use std::collections::BTreeMap;
use std::fs;

use tempfile::tempdir;

use agnt_kernel::plugin::{PluginCommand, PluginCommandSummary};

use super::agents::load_agents_chain;
use super::fuzzy::fuzzy_matches;
use super::skills::{
    SkillResolveError, SkillSource, discover_skill_catalog, extract_skill_description,
    render_available_skills_preamble_from_catalog, resolve_explicit_skill_request,
};
use super::slash::{
    InlineSlashSuggestion, SLASH_COMMAND_ORDER, SlashCommand, SlashParseResult, extract_session_id,
    filter_inline_slash_suggestions, parse_slash_command, resolve_plugin_command,
    resolve_plugin_prompt,
};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;
