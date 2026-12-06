use serde_json::Value as JsonValue;
use std::path::Path;

use super::tmux_common::{parse_args, run_tmux};
use super::{ErrorRecord, ToolErrorKind, builtin_tool::BuiltinTool};
use agnt_kernel::bus::CancelTx;

#[derive(Debug, serde::Deserialize)]
pub struct LayoutArgs {
    pub action: String,
    pub session: String,
    pub window: String,
    pub layout: String,
}

pub struct TmuxLayoutTool;

impl BuiltinTool for TmuxLayoutTool {
    const NAME: &'static str = "tmux_layout";

    async fn execute(
        arguments: &JsonValue,
        _cwd: &Path,
        _cancel: &CancelTx,
    ) -> Result<JsonValue, ErrorRecord> {
        let args: LayoutArgs = parse_args(arguments)?;

        match args.action.as_str() {
            "select" => {
                let target = format!("{}:{}", args.session, args.window);
                run_tmux(&["select-layout", "-t", &target, &args.layout]).await?;
                Ok(serde_json::json!({
                    "session": args.session,
                    "window": args.window,
                    "layout": args.layout,
                }))
            }
            other => Err(ErrorRecord::new(
                ToolErrorKind::InvalidArgs,
                format!("Unknown tmux_layout action '{other}'"),
            )),
        }
    }
}

#[cfg(test)]
#[path = "../../../test/tools/handler/tmux_layout.rs"]
mod tests;
