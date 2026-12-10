use std::path::Path;

use serde_json::Value as JsonValue;

use super::super::ErrorRecord;
use super::args::{
    AstMode, DefinitionsArgs, ModeArgs, NodesArgs, OutlineArgs, QueryArgs, RefsArgs, TreeArgs,
    parse_args,
};
use super::grammar::GrammarStores;
use super::logic::{
    definitions_logic, nodes_logic, outline_logic, query_logic, refs_logic, tree_logic,
};
use crate::types::ToolOutput;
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
}

pub struct AstQueryTool;

impl GrammarTool for AstQueryTool {
    const NAME: &'static str = "ast_query";

    async fn run(
        args: &JsonValue,
        cwd: &Path,
        _cancel: &CancelTx,
        stores: &GrammarStores,
    ) -> Result<ToolOutput, ErrorRecord> {
        let args: QueryArgs = parse_args(args)?;
        Ok(query_logic(stores, &args, cwd)?.into())
    }
}

pub struct AstNodesTool;

impl GrammarTool for AstNodesTool {
    const NAME: &'static str = "ast_nodes";

    async fn run(
        args: &JsonValue,
        cwd: &Path,
        _cancel: &CancelTx,
        stores: &GrammarStores,
    ) -> Result<ToolOutput, ErrorRecord> {
        let args: NodesArgs = parse_args(args)?;
        Ok(nodes_logic(stores, &args, cwd)?.into())
    }
}

pub struct AstRefsTool;

impl GrammarTool for AstRefsTool {
    const NAME: &'static str = "ast_refs";

    async fn run(
        args: &JsonValue,
        cwd: &Path,
        _cancel: &CancelTx,
        stores: &GrammarStores,
    ) -> Result<ToolOutput, ErrorRecord> {
        let args: RefsArgs = parse_args(args)?;
        Ok(refs_logic(stores, &args, cwd)?.into())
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
            AstMode::Outline => {
                let args: OutlineArgs = parse_args(args)?;
                Ok(outline_logic(stores, &args, cwd)?.into())
            }
            AstMode::Definitions => {
                let args: DefinitionsArgs = parse_args(args)?;
                Ok(definitions_logic(stores, &args, cwd)?.into())
            }
        }
    }
}
