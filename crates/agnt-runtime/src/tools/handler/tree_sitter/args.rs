use serde_json::Value as JsonValue;

use super::super::{ErrorRecord, ToolErrorKind};
use super::page::Page;

/// The paging pair every row mode reads: the page size, its pre-paging name,
/// and the 0-based skip.
#[derive(Debug, serde::Deserialize)]
pub(super) struct PageArgs {
    #[serde(default)]
    pub(super) limit: Option<usize>,
    /// The pre-paging name for `limit`; a call that names both keeps `limit`.
    #[serde(default)]
    pub(super) max_matches: Option<usize>,
    #[serde(default)]
    pub(super) offset: Option<usize>,
}

impl PageArgs {
    /// The page size: `limit`, or the legacy `max_matches`, or the mode default.
    pub(super) fn page_size(&self, default: usize) -> usize {
        self.limit.or(self.max_matches).unwrap_or(default)
    }

    /// The page the call asked for, or `None` when it named no offset: the
    /// legacy cap regime.
    pub(super) fn page(&self, default: usize) -> Option<Page> {
        self.offset.map(|offset| Page {
            offset,
            limit: self.page_size(default),
        })
    }
}

#[derive(Debug, serde::Deserialize)]
pub(super) struct QueryArgs {
    pub(super) path: String,
    pub(super) language: String,
    pub(super) query: String,
    #[serde(default)]
    pub(super) captures: Option<Vec<String>>,
    #[serde(flatten)]
    pub(super) page: PageArgs,
    #[serde(default)]
    pub(super) include_text: Option<bool>,
}

#[derive(Debug, serde::Deserialize)]
pub(super) struct NodesArgs {
    pub(super) path: String,
    pub(super) language: String,
    pub(super) node_type: String,
    #[serde(flatten)]
    pub(super) page: PageArgs,
    #[serde(default)]
    pub(super) include_text: Option<bool>,
}

#[derive(Debug, serde::Deserialize)]
pub(super) struct RefsArgs {
    pub(super) path: String,
    pub(super) language: String,
    pub(super) name: String,
    #[serde(flatten)]
    pub(super) page: PageArgs,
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
    #[serde(flatten)]
    pub(super) page: PageArgs,
}

#[derive(Debug, serde::Deserialize)]
pub(super) struct DefinitionsArgs {
    pub(super) path: String,
    pub(super) language: String,
    #[serde(flatten)]
    pub(super) page: PageArgs,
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

/// The name this mode answers to in a caller error.
impl AstMode {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Query => "query",
            Self::Nodes => "nodes",
            Self::Refs => "refs",
            Self::Tree => "tree",
            Self::Outline => "outline",
            Self::Definitions => "definitions",
        }
    }
}

/// The name the call's own arguments give its mode, when they name one the
/// tool knows.
fn mode_name(args: &JsonValue) -> Option<&'static str> {
    serde_json::from_value::<ModeArgs>(args.clone())
        .ok()
        .map(|ModeArgs { mode }| mode.name())
}

/// Deserialize one mode's arguments, reporting a bad shape as a caller error.
///
/// A call that names a known mode carries that mode in the message, so a
/// missing required field says which mode needed it as well as which field is
/// absent.
pub(super) fn parse_args<T: serde::de::DeserializeOwned>(
    args: &JsonValue,
) -> Result<T, ErrorRecord> {
    serde_json::from_value(args.clone()).map_err(|e| {
        let mode = mode_name(args)
            .map(|name| format!(" for mode '{name}'"))
            .unwrap_or_default();
        ErrorRecord::new(
            ToolErrorKind::InvalidArgs,
            format!("Invalid ast arguments{mode}: {e}"),
        )
    })
}
