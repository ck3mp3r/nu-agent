use std::path::Path;

use serde_json::Value as JsonValue;

use super::super::ErrorRecord;
use super::args::{
    AstMode, DefinitionsArgs, ModeArgs, NodesArgs, OutlineArgs, QueryArgs, RefsArgs, TreeArgs,
    parse_args,
};
use super::face::{
    DefinitionsShape, MatchesShape, NodesShape, OutlineShape, RefsShape, TreeShape, shaped_face,
};
use super::grammar::GrammarStores;
use super::logic::{
    definitions_logic, nodes_logic, outline_logic, query_logic, refs_logic, tree_logic,
};
use crate::types::{ToolOutput, ToolResultContent};
use agnt_kernel::bus::CancelTx;

/// An AST tool run against the process grammar stores.
///
/// The stores are a parameter, never a global: the composition root assembles
/// them once and the registration seam hands them to every AST call.
pub(crate) trait GrammarTool {
    const NAME: &'static str;

    fn run(
        args: &JsonValue,
        cwd: &Path,
        cancel: &CancelTx,
        stores: &GrammarStores,
    ) -> impl std::future::Future<Output = Result<ToolOutput, ErrorRecord>> + Send;

    /// The text this tool's answer presents: the one face the model reads, the
    /// settle record stores, and the replay folds.
    ///
    /// The call's arguments reach the face because `ast`'s mode is parsed from
    /// them: the outline face and the definitions face differ by entry keys
    /// alone, so a face that could not see the mode could not tell them apart.
    /// The default keeps the blocks' own face for every mode that has not named
    /// its shape yet.
    fn model_face(args: &JsonValue, content: &[ToolResultContent]) -> String {
        let _ = args;
        crate::tools::limits::blocks_face(content).unwrap_or_default()
    }
}

pub struct AstQueryTool;

impl GrammarTool for AstQueryTool {
    const NAME: &'static str = "ast_query";

    async fn run(
        args: &JsonValue,
        cwd: &Path,
        cancel: &CancelTx,
        stores: &GrammarStores,
    ) -> Result<ToolOutput, ErrorRecord> {
        let args: QueryArgs = parse_args(args)?;
        Ok(query_logic(stores, &args, cwd, cancel)?.into())
    }

    /// The call's face is one `match {n}:` head per match, then each capture's
    /// `name: text @ start_row:start_col-end_row:end_col` in 1-based numbers,
    /// then the count line.
    fn model_face(_args: &JsonValue, content: &[ToolResultContent]) -> String {
        shaped_face::<MatchesShape>(content)
    }
}

pub struct AstNodesTool;

impl GrammarTool for AstNodesTool {
    const NAME: &'static str = "ast_nodes";

    async fn run(
        args: &JsonValue,
        cwd: &Path,
        cancel: &CancelTx,
        stores: &GrammarStores,
    ) -> Result<ToolOutput, ErrorRecord> {
        let args: NodesArgs = parse_args(args)?;
        Ok(nodes_logic(stores, &args, cwd, cancel)?.into())
    }

    /// The call's face is one `@ start_row:start_col-end_row:end_col` line per
    /// node in 1-based numbers, its text appended when the call asked for text,
    /// then the count line.
    fn model_face(_args: &JsonValue, content: &[ToolResultContent]) -> String {
        shaped_face::<NodesShape>(content)
    }
}

pub struct AstRefsTool;

impl GrammarTool for AstRefsTool {
    const NAME: &'static str = "ast_refs";

    async fn run(
        args: &JsonValue,
        cwd: &Path,
        cancel: &CancelTx,
        stores: &GrammarStores,
    ) -> Result<ToolOutput, ErrorRecord> {
        let args: RefsArgs = parse_args(args)?;
        Ok(refs_logic(stores, &args, cwd, cancel)?.into())
    }

    /// The call's face is one `name: text @ start_row:start_col-end_row:end_col`
    /// line per occurrence, then the count line.
    fn model_face(_args: &JsonValue, content: &[ToolResultContent]) -> String {
        shaped_face::<RefsShape>(content)
    }
}

pub struct AstTreeTool;

impl GrammarTool for AstTreeTool {
    const NAME: &'static str = "ast_tree";

    async fn run(
        args: &JsonValue,
        cwd: &Path,
        _cancel: &CancelTx,
        stores: &GrammarStores,
    ) -> Result<ToolOutput, ErrorRecord> {
        let args: TreeArgs = parse_args(args)?;
        Ok(tree_logic(stores, &args, cwd)?.into())
    }

    /// The call's face is the `tree` sexp string alone.
    fn model_face(_args: &JsonValue, content: &[ToolResultContent]) -> String {
        shaped_face::<TreeShape>(content)
    }
}

/// The outline walk: each definition carrying the definitions nested inside it.
pub(crate) struct AstOutlineTool;

impl GrammarTool for AstOutlineTool {
    const NAME: &'static str = "ast_outline";

    async fn run(
        args: &JsonValue,
        cwd: &Path,
        cancel: &CancelTx,
        stores: &GrammarStores,
    ) -> Result<ToolOutput, ErrorRecord> {
        let args: OutlineArgs = parse_args(args)?;
        Ok(outline_logic(stores, &args, cwd, cancel)?.into())
    }

    /// The call's face is one `kind name @ start_row:start_col` line per
    /// definition in 1-based numbers, each nested level indented two spaces
    /// further than its parent, then the count line.
    fn model_face(_args: &JsonValue, content: &[ToolResultContent]) -> String {
        shaped_face::<OutlineShape>(content)
    }
}

/// The definitions walk: every definition, flattened.
pub(crate) struct AstDefinitionsTool;

impl GrammarTool for AstDefinitionsTool {
    const NAME: &'static str = "ast_definitions";

    async fn run(
        args: &JsonValue,
        cwd: &Path,
        cancel: &CancelTx,
        stores: &GrammarStores,
    ) -> Result<ToolOutput, ErrorRecord> {
        let args: DefinitionsArgs = parse_args(args)?;
        Ok(definitions_logic(stores, &args, cwd, cancel)?.into())
    }

    /// The call's face is one `kind name @ start_row:start_col` line per
    /// definition in 1-based numbers, flat whatever depth the walk found it at,
    /// then the count line.
    fn model_face(_args: &JsonValue, content: &[ToolResultContent]) -> String {
        shaped_face::<DefinitionsShape>(content)
    }
}

/// The one AST tool the runtime registers: the call's `mode` selects the
/// argument shape and the walk.
pub(crate) struct AstTool;

impl GrammarTool for AstTool {
    const NAME: &'static str = "ast";

    async fn run(
        args: &JsonValue,
        cwd: &Path,
        cancel: &CancelTx,
        stores: &GrammarStores,
    ) -> Result<ToolOutput, ErrorRecord> {
        let ModeArgs { mode } = parse_args(args)?;
        match mode {
            AstMode::Query => AstQueryTool::run(args, cwd, cancel, stores).await,
            AstMode::Nodes => AstNodesTool::run(args, cwd, cancel, stores).await,
            AstMode::Refs => AstRefsTool::run(args, cwd, cancel, stores).await,
            AstMode::Tree => AstTreeTool::run(args, cwd, cancel, stores).await,
            AstMode::Outline => AstOutlineTool::run(args, cwd, cancel, stores).await,
            AstMode::Definitions => AstDefinitionsTool::run(args, cwd, cancel, stores).await,
        }
    }

    /// The call's face is the face of the mode its arguments name.
    ///
    /// The mode is parsed, never searched for in the text: a call that names no
    /// mode the tool knows keeps the blocks' own face.
    fn model_face(args: &JsonValue, content: &[ToolResultContent]) -> String {
        let Ok(ModeArgs { mode }) = parse_args::<ModeArgs>(args) else {
            return crate::tools::limits::blocks_face(content).unwrap_or_default();
        };
        match mode {
            AstMode::Query => AstQueryTool::model_face(args, content),
            AstMode::Nodes => AstNodesTool::model_face(args, content),
            AstMode::Refs => AstRefsTool::model_face(args, content),
            AstMode::Tree => AstTreeTool::model_face(args, content),
            AstMode::Outline => AstOutlineTool::model_face(args, content),
            AstMode::Definitions => AstDefinitionsTool::model_face(args, content),
        }
    }
}
