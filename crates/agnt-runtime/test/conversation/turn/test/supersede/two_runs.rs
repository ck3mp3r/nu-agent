//! The two-run turn: the side-call's summary is spliced between the runs, and the
//! second run answers the turn.

use super::*;

use crate::conversation::turn::executor::{ExecuteInput, ExecuteOutcome, TurnExecutor};
use rig_memory::summary_author;

/// WHEN the threshold decision asks for the summary on its own, THE execute_turn
/// loop SHALL splice it between the two runs AND SHALL answer with pass two's
/// text.
#[tokio::test]
async fn side_call_summary_splices_between_the_runs_and_pass_two_answers() -> Result<()> {
    // -- Setup & Fixtures: an over-threshold session, and a model whose first
    // scripted turn answers the side-call, whose second answers pass one, and
    // whose third answers the turn over the spliced summary.
    let (temp_dir, memory) = make_compacting_memory();
    let _keep_alive = temp_dir;
    seed_conversation(&memory).await?;
    let store = memory
        .rig_store(CONV)
        .await
        .map_err(|e| format!("rig store should open: {e:?}"))?;
    let model = MockCompletionModel::from_stream_turns([
        vec![
            MockStreamEvent::Text(SUMMARY.to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
        vec![
            MockStreamEvent::Text(FINAL.to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
        vec![
            MockStreamEvent::Text(ANSWER.to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
    ])
    .priced_as(turn_spec()?);
    let bus = crate::bus::Bus::default();
    let conversation = TurnConversation {
        memory,
        conversation_id: CONV.to_string(),
        agent: String::new(),
        has_session: true,
        dyn_model: shared_handle(model),
        compaction: test_compaction_config(bus.clone()),
    };
    let input = TurnInput {
        prompt: "Hello".to_string(),
        preamble: None,
        augmentation: None,
        context: None,
        max_turns: None,
    };
    let tool_infra = executor::ToolInfra {
        store_latch: Default::default(),
        pending_summary: Default::default(),
        closure_registry: Arc::new(ClosureRegistry::default()),
        mcp_registry: Arc::new(McpToolRegistry::empty()),
        tool_server_handle: rig::tool::server::ToolServer::new().run(),
        visible_tool_definitions: vec![],
        circuit_breaker: default_circuit_breaker(),
        doom_state: default_doom_state(),
        output_repetition: default_output_repetition(),
        repetition_guard: default_repetition_guard(),
        meter: default_meter(),
        turn_usage: crate::hook::TurnUsage::default(),
        session_usage: crate::hook::TurnUsage::default(),
        bus: bus.clone(),
        cwd: std::path::PathBuf::from("/tmp"),
    };
    let config = Config::default();
    let ctx = TurnContext::new(conversation, input, tool_infra, &config);

    // -- Exec
    let result = execute_turn(ctx, MockResolver(PermissionDecision::Allow))
        .await
        .map_err(|e| format!("execute_turn should succeed: {e:?}"))?;

    // -- Check: pass two answered, and the folded store leads with the summary.
    assert!(
        result.text.contains(ANSWER),
        "the turn must report pass two's text, got {:?}",
        result.text
    );
    let conversation = rig_memory::load(&*store, CONV)?;
    let first = conversation
        .entries()
        .next()
        .ok_or("the compacted conversation is non-empty")?;
    assert_eq!(
        first.author,
        Some(&summary_author()),
        "the next run must load the summary first"
    );
    assert!(
        user_texts(&conversation)
            .iter()
            .any(|text| text.contains(SUMMARY)),
        "the folded conversation must carry the summary"
    );
    assert!(
        assistant_texts(&conversation)
            .iter()
            .all(|text| text != SUMMARY),
        "the side-call must not read back as an assistant turn"
    );
    assert!(
        assistant_texts(&conversation)
            .iter()
            .any(|text| text == FINAL),
        "pass one's own answer must stay in the history, assistant texts: {:?}",
        assistant_texts(&conversation)
    );
    Ok(())
}

/// WHEN the turn's own compaction spliced the store between its two passes, THE
/// cancelled pass two SHALL still persist its delta: the moved-log guard compares
/// the store with the length the writing attempt started from, and the splice the
/// turn itself made is what set that length.
#[tokio::test]
async fn spliced_turn_persists_a_cancelled_pass_two() -> Result<()> {
    // -- Setup & Fixtures: an over-threshold session seeded longer than the
    // turn's own splice leaves the log, so a stale pre-turn count would leave the
    // guard unmatched; and a model whose first scripted turn answers the
    // side-call, whose second answers pass one, and whose third calls the tool
    // that cancels the turn.
    let mut memory_state = crate::conversation::state::memory::MemoryState::new(
        crate::session::RigStoreConfig::in_memory(),
    );
    seed_turns(memory_state.memory(), 8).await?;
    let model = MockCompletionModel::from_stream_turns([
        vec![
            MockStreamEvent::Text(SUMMARY.to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
        vec![
            MockStreamEvent::Text(FINAL.to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
        vec![
            MockStreamEvent::tool_call("tc-cancel", CANCELLING_TOOL, serde_json::json!({})),
            MockStreamEvent::final_response_with_default_usage(),
        ],
        vec![
            MockStreamEvent::Text("unreachable".to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
    ])
    .priced_as(turn_spec()?);
    let bus = crate::bus::Bus::default();
    let tool_infra = executor::ToolInfra {
        store_latch: Default::default(),
        pending_summary: Default::default(),
        closure_registry: Arc::new(ClosureRegistry::default()),
        mcp_registry: Arc::new(McpToolRegistry::empty()),
        tool_server_handle: rig::tool::server::ToolServer::new()
            .tool(executor::test_utils::CancellingTool::new(bus.clone()))
            .run(),
        visible_tool_definitions: vec![ToolDefinition {
            annotations: crate::types::ToolAnnotations::default(),
            name: ToolName::new(CANCELLING_TOOL)?,
            description: "cancels the turn".to_string(),
            parameters: serde_json::json!({"type": "object", "properties": {}}),
        }],
        circuit_breaker: default_circuit_breaker(),
        doom_state: default_doom_state(),
        output_repetition: default_output_repetition(),
        repetition_guard: default_repetition_guard(),
        meter: default_meter(),
        turn_usage: crate::hook::TurnUsage::default(),
        session_usage: crate::hook::TurnUsage::default(),
        bus: bus.clone(),
        cwd: std::path::PathBuf::from("/tmp"),
    };
    let config = Config::default();
    let mut executor = TurnExecutor::new(
        &config,
        &mut memory_state,
        tool_infra,
        shared_handle(model),
        test_compaction_config(bus.clone()),
    );

    // -- Exec: the turn is the executor's, so its cancelled pass persists.
    let outcome = executor
        .execute(
            ExecuteInput {
                prompt: "Hello".to_string(),
                preamble: None,
                augmentation: None,
                context: None,
                task_id: None,
            },
            MockResolver(PermissionDecision::Allow),
            Some(CONV),
        )
        .await
        .map_err(|e| format!("a cancelled turn must be Ok: {e:?}"))?;

    // -- Check: the turn stopped, and the store holds what both passes produced.
    assert!(
        matches!(outcome, ExecuteOutcome::EarlyReturn(_)),
        "a cancelled turn returns EarlyReturn"
    );
    let store = memory_state
        .inner_memory()
        .rig_store(CONV)
        .await
        .map_err(|e| format!("rig store should open: {e:?}"))?;
    let conversation = rig_memory::load(&*store, CONV)?;
    let first = conversation
        .entries()
        .next()
        .ok_or("the compacted conversation is non-empty")?;
    assert_eq!(
        first.author,
        Some(&summary_author()),
        "the turn's own splice must still lead the store"
    );
    assert!(
        assistant_texts(&conversation)
            .iter()
            .any(|text| text == FINAL),
        "pass one's answer must stay in the history, assistant texts: {:?}",
        assistant_texts(&conversation)
    );
    let calls = tool_call_ids(&conversation);
    assert!(
        calls.iter().any(|id| id == "tc-cancel"),
        "pass two's committed call must be recovered into the store; calls: {calls:?}"
    );
    Ok(())
}

/// WHEN the splice landed between the two runs, THEN the prompt the turn sent
/// SHALL reach pass two's request once: the splice keeps pass one's copy in the
/// store, and the loop drops it before pass two sends the prompt again.
#[tokio::test]
async fn pass_two_sends_the_turn_prompt_once() -> Result<()> {
    let (temp_dir, memory) = make_compacting_memory();
    let _keep_alive = temp_dir;
    seed_conversation(&memory).await?;
    let store = memory
        .rig_store(CONV)
        .await
        .map_err(|e| format!("rig store should open: {e:?}"))?;
    let model = MockCompletionModel::from_stream_turns([
        vec![
            MockStreamEvent::Text(SUMMARY.to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
        vec![
            MockStreamEvent::Text(FINAL.to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
        vec![
            MockStreamEvent::Text(ANSWER.to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
    ])
    .priced_as(turn_spec()?);
    let model_handle = model.clone();
    let bus = crate::bus::Bus::default();
    let conversation = TurnConversation {
        memory,
        conversation_id: CONV.to_string(),
        agent: String::new(),
        has_session: true,
        dyn_model: shared_handle(model),
        compaction: test_compaction_config(bus.clone()),
    };
    let input = TurnInput {
        prompt: "Hello".to_string(),
        preamble: None,
        augmentation: None,
        context: None,
        max_turns: None,
    };
    let tool_infra = executor::ToolInfra {
        store_latch: Default::default(),
        pending_summary: Default::default(),
        closure_registry: Arc::new(ClosureRegistry::default()),
        mcp_registry: Arc::new(McpToolRegistry::empty()),
        tool_server_handle: rig::tool::server::ToolServer::new().run(),
        visible_tool_definitions: vec![],
        circuit_breaker: default_circuit_breaker(),
        doom_state: default_doom_state(),
        output_repetition: default_output_repetition(),
        repetition_guard: default_repetition_guard(),
        meter: default_meter(),
        turn_usage: crate::hook::TurnUsage::default(),
        session_usage: crate::hook::TurnUsage::default(),
        bus: bus.clone(),
        cwd: std::path::PathBuf::from("/tmp"),
    };
    let config = Config::default();
    let ctx = TurnContext::new(conversation, input, tool_infra, &config);

    let result = execute_turn(ctx, MockResolver(PermissionDecision::Allow))
        .await
        .map_err(|e| format!("execute_turn should succeed: {e:?}"))?;
    let _ = result;

    let conversation = rig_memory::load(&*store, CONV)?;
    let hellos = user_texts(&conversation)
        .iter()
        .filter(|text| text.as_str() == "Hello")
        .count();
    let requests = model_handle.requests();
    let last = requests.last().ok_or("a request was recorded")?;
    let last_hellos = last
        .chat_history
        .iter()
        .filter(|message| {
            matches!(&***message, crate::types::Message::User { content }
                if content.iter().any(|item| matches!(item, crate::types::UserContent::Text(t) if t.text == "Hello")))
        })
        .count();
    assert_eq!(
        last_hellos, 1,
        "pass two's request must carry the turn's prompt once"
    );
    assert_eq!(
        hellos, 1,
        "the stored conversation must carry the turn's prompt once"
    );
    Ok(())
}

/// WHEN the provider refused the previous turn's request as too long, THEN the
/// next turn SHALL land the stashed summary, answer from the summarized context,
/// and leave the store leading with that summary.
#[tokio::test]
async fn overflow_refusal_recovers_on_the_next_turn() -> Result<()> {
    let (temp_dir, memory) = make_compacting_memory();
    let _keep_alive = temp_dir;
    seed_conversation(&memory).await?;
    let store = memory
        .rig_store(CONV)
        .await
        .map_err(|e| format!("rig store should open: {e:?}"))?;
    let model = MockCompletionModel::from_stream_turns([
        vec![
            MockStreamEvent::Text(SUMMARY.to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
        vec![MockStreamEvent::error("context_length_exceeded")],
        vec![
            MockStreamEvent::Text(ANSWER.to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
    ])
    .priced_as(turn_spec()?);
    let bus = crate::bus::Bus::default();
    let compaction = test_compaction_config(bus.clone());
    compaction.mark_overflowed();
    let conversation = TurnConversation {
        memory,
        conversation_id: CONV.to_string(),
        agent: String::new(),
        has_session: true,
        dyn_model: shared_handle(model),
        compaction,
    };
    let input = TurnInput {
        prompt: "Hello".to_string(),
        preamble: None,
        augmentation: None,
        context: None,
        max_turns: None,
    };
    let tool_infra = executor::ToolInfra {
        store_latch: Default::default(),
        pending_summary: Default::default(),
        closure_registry: Arc::new(ClosureRegistry::default()),
        mcp_registry: Arc::new(McpToolRegistry::empty()),
        tool_server_handle: rig::tool::server::ToolServer::new().run(),
        visible_tool_definitions: vec![],
        circuit_breaker: default_circuit_breaker(),
        doom_state: default_doom_state(),
        output_repetition: default_output_repetition(),
        repetition_guard: default_repetition_guard(),
        meter: default_meter(),
        turn_usage: crate::hook::TurnUsage::default(),
        session_usage: crate::hook::TurnUsage::default(),
        bus: bus.clone(),
        cwd: std::path::PathBuf::from("/tmp"),
    };
    let config = Config::default();
    let ctx = TurnContext::new(conversation, input, tool_infra, &config);

    let outcome = execute_turn(ctx, MockResolver(PermissionDecision::Allow)).await;
    let conversation = rig_memory::load(&*store, CONV)?;
    let first_is_summary = conversation
        .entries()
        .next()
        .is_some_and(|entry| entry.author == Some(&summary_author()));
    let outcome = outcome.map_err(|e| format!("the turn after the refusal must answer: {e:?}"))?;
    assert!(
        outcome.text.contains(ANSWER),
        "pass two answers the turn over the summarized context, got {:?}",
        outcome.text
    );
    assert!(
        first_is_summary,
        "the stashed summary must land, leading the store"
    );
    Ok(())
}
