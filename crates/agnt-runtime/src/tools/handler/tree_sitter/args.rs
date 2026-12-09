use serde_json::Value as JsonValue;

use super::super::{ErrorRecord, ToolErrorKind};

#[derive(Debug, serde::Deserialize)]
pub(super) struct QueryArgs {
    pub(super) path: String,
    pub(super) language: String,
    pub(super) query: String,
    #[serde(default)]
    pub(super) captures: Option<Vec<String>>,
    #[serde(default)]
    pub(super) max_matches: Option<usize>,
    #[serde(default)]
    pub(super) include_text: Option<bool>,
}

#[derive(Debug, serde::Deserialize)]
pub(super) struct NodesArgs {
    pub(super) path: String,
    pub(super) language: String,
    pub(super) node_type: String,
    #[serde(default)]
    pub(super) max_matches: Option<usize>,
    #[serde(default)]
    pub(super) include_text: Option<bool>,
}

#[derive(Debug, serde::Deserialize)]
pub(super) struct RefsArgs {
    pub(super) path: String,
    pub(super) language: String,
    pub(super) name: String,
    #[serde(default)]
    pub(super) max_matches: Option<usize>,
}

#[derive(Debug, serde::Deserialize)]
pub(super) struct TreeArgs {
    pub(super) path: String,
    pub(super) language: String,
    #[serde(default)]
    pub(super) max_depth: Option<usize>,
}

#[derive(Debug, serde::Deserialize)]
pub(super) struct OutlineArgs {
    pub(super) path: String,
    pub(super) language: String,
}

#[derive(Debug, serde::Deserialize)]
pub(super) struct DefinitionsArgs {
    pub(super) path: String,
    pub(super) language: String,
}

/// The `ast` tool's mode: which argument shape a call carries, and which walk
/// runs.
#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum AstMode {
    Query,
    Nodes,
    Refs,
    Tree,
    Outline,
    Definitions,
}

/// The one field the `ast` tool reads before its mode's own arguments.
#[derive(Debug, serde::Deserialize)]
pub(super) struct ModeArgs {
    pub(super) mode: AstMode,
}

/// Deserialize one mode's arguments, reporting a bad shape as a caller error.
pub(super) fn parse_args<T: serde::de::DeserializeOwned>(
    args: &JsonValue,
) -> Result<T, ErrorRecord> {
    serde_json::from_value(args.clone()).map_err(|e| {
        ErrorRecord::new(
            ToolErrorKind::InvalidArgs,
            format!("Invalid ast arguments: {e}"),
        )
    })
}
