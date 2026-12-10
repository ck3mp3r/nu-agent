//! The settled record face a multi-block tool output carries.
//!
//! The record's `text` is the blocks' model-visible face — their text joined
//! with `\n` — not a re-serialization of the block list. The replay folds the
//! same face from the stored blocks, so a two-block success reads the same live
//! and replayed.

use super::*;

use crate::hook::permission_resolver::{AsyncPermissionResolver, PermissionDecision};
use crate::types::{ToolName, ToolOutput, ToolResultContent};

/// Resolver that allows every call: this test drives the settle face, not the
/// permission flow.
#[derive(Clone)]
struct AllowAllResolver;

impl AsyncPermissionResolver for AllowAllResolver {
    async fn resolve(
        &self,
        _tool_name: &str,
        _arguments: &str,
        _tool_call_id: Option<String>,
        _dispositions: &crate::bus::DispositionsTx,
        _facts: &crate::bus::FactsTx,
        _cancel: &crate::bus::CancelTx,
    ) -> PermissionDecision {
        PermissionDecision::Allow
    }
}

/// A tool answering on two content blocks: stdout then stderr, as `nu` does.
fn two_block_tool(name: &str) -> Result<rig::tool::DynamicTool> {
    Ok(rig::tool::DynamicTool::new(
        ToolName::new(name)?,
        "A stub that answers on both streams",
        serde_json::json!({"type": "object", "properties": {}}),
        |_args| {
            Box::pin(async move {
                ToolOutput::content(vec![
                    ToolResultContent::text("out"),
                    ToolResultContent::text("err"),
                ])
            })
        },
    ))
}

/// WHEN a tool settles a two-block output, THE `ToolRecord::Completed` outcome
/// SHALL carry the blocks' text joined with `\n`, never the serialized blocks.
#[tokio::test]
async fn on_outcome_two_block_success_settles_the_joined_face() -> Result<()> {
    // -- Setup & Fixtures
    let bus = Bus::default();
    let fixture = HookStateFixture::default().with_compaction_bus(bus.clone());
    let hook = build_chain(bus.clone(), AllowAllResolver, fixture);
    let model = MockCompletionModel::from_stream_turns([
        vec![
            MockStreamEvent::tool_call("tc1", "two_streams", serde_json::json!({})),
            MockStreamEvent::final_response_with_default_usage(),
        ],
        vec![MockStreamEvent::final_response_with_default_usage()],
    ])
    .erase();
    let agent = rig::agent::AgentBuilder::new(model)
        .add_hook(hook)
        .dynamic_tool(two_block_tool("two_streams")?)
        .build();
    // Subscribe BEFORE driving the stream — broadcast sends are not buffered
    // for later subscribers.
    let mut ui_rx = bus.stream().subscribe();

    // -- Exec
    let mut stream = agent.prompt("run").max_turns(16).stream();
    while stream.next().await.is_some() {}

    // -- Check
    let mut texts = Vec::new();
    while let Ok(event) = ui_rx.try_recv() {
        if let SessionRecord::Tool(ToolRecord::Completed { outcome, .. }) = event {
            texts.push((outcome.status(), outcome.text().to_string()));
        }
    }
    assert_eq!(
        texts,
        vec![(ToolStatus::Success, "out\nerr".to_string())],
        "a two-block success must settle the joined face, not the serialized blocks"
    );
    Ok(())
}
