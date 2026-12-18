//! The channel resolver: the card a surface is handed, and the record it settles.

use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

use super::*;
use crate::plugin::PluginPreviews;

// region:    --- Tests

/// WHEN a call's policy is `Ask`, THEN the card SHALL be published on the
/// surface's ask channel, and the record the surface settles SHALL close the bus
/// gate and become the decision — an answer naming another ask decides nothing.
#[tokio::test]
async fn test_hook_permission_resolver_channel_takes_the_settled_record() -> Result<()> {
    // -- Setup & Fixtures
    let (resolver, asks, answers, bus) = make_channel(ask_global_with_read_allowed_config());
    let mut permission_rx = bus.dispositions().subscribe();
    let resolve_task = spawn_resolve(resolver, bus.clone());
    let PermissionRecord::Requested {
        request_id,
        ref call,
        ..
    } = next_ask(asks).await?
    else {
        return Err("the ask must reach the surface as a card".into());
    };
    assert_eq!(
        call.name.0, ASK_TOOL,
        "the card must name the call it gates"
    );

    // -- Exec
    // A card answered for another ask is not this ask's decision.
    answers.send(PermissionRecord::Decided {
        request_id: agnt_kernel::RequestId::mint(),
        decision: ProtocolPermissionDecision::Deny,
        rule_identity: "another-rule".to_string(),
    })?;
    answers.send(PermissionRecord::Decided {
        request_id: request_id.clone(),
        decision: ProtocolPermissionDecision::AllowOnce,
        rule_identity: "global-ask".to_string(),
    })?;
    let decision = settle(resolve_task).await?;

    // -- Check
    assert_eq!(
        decision,
        PermissionDecision::Allow,
        "the settled record must decide the call"
    );
    let records = drain(&mut permission_rx);
    assert!(
        records.iter().any(|record| matches!(
            record,
            PermissionRecord::Decided { request_id: settled, decision: ProtocolPermissionDecision::AllowOnce, .. }
                if *settled == request_id
        )),
        "the record the surface settled must be the one the bus publishes: {records:?}"
    );
    Ok(())
}

/// WHEN the ask times out, THEN the resolver SHALL answer `Deny` naming the
/// timeout, SHALL settle the gate with the timeout record, and SHALL hand that
/// record to the surface so the card it drew collapses.
#[tokio::test]
async fn test_hook_permission_resolver_channel_timeout_denies() -> Result<()> {
    // -- Setup & Fixtures
    let permissions = ask_global_with_read_allowed_config()
        .with_decision_timeout(Some(Duration::from_millis(50)));
    let (resolver, asks, _answers, bus) = make_channel(permissions);
    let mut permission_rx = bus.dispositions().subscribe();
    let resolve_task = spawn_resolve(resolver, bus.clone());

    // -- Exec
    let decision = settle(resolve_task).await?;
    let surfaced = next_asks(asks, 2).await?;

    // -- Check
    match decision {
        PermissionDecision::Deny { reason } => assert_eq!(
            reason, DECISION_TIMED_OUT_DENY_REASON,
            "the timeout denial must name the timeout, not the rule's generic text"
        ),
        other => return Err(format!("an unanswered ask must deny, got {other:?}").into()),
    }
    let Some(PermissionRecord::Requested { request_id, .. }) = surfaced.first() else {
        return Err(format!("the surface is handed a card first, not {surfaced:?}").into());
    };
    let records = drain(&mut permission_rx);
    assert!(
        records.iter().any(|record| matches!(
            record,
            PermissionRecord::TimedOut { request_id: timed_out } if timed_out == request_id
        )),
        "the timeout record must name the timed-out ask: {records:?}"
    );
    assert!(
        matches!(surfaced.get(1), Some(PermissionRecord::TimedOut { request_id: ended }) if ended == request_id),
        "the record that ended the ask must reach the surface's ask channel: {surfaced:?}"
    );
    Ok(())
}

/// WHEN the surface is gone before it answers, THEN the resolver SHALL deny and
/// SHALL settle the gate as cancelled — an unanswered card ends, it does not
/// hang.
#[tokio::test]
async fn test_hook_permission_resolver_channel_surface_gone_denies() -> Result<()> {
    // -- Setup & Fixtures
    let permissions = ask_global_with_read_allowed_config().with_decision_timeout(None);
    let (resolver, asks, answers, bus) = make_channel(permissions);
    let mut permission_rx = bus.dispositions().subscribe();
    let resolve_task = spawn_resolve(resolver, bus.clone());
    let PermissionRecord::Requested { request_id, .. } = next_ask(asks).await? else {
        return Err("the ask must reach the surface as a card".into());
    };

    // -- Exec
    // The surface drops its end: no answer can arrive any more.
    drop(answers);
    let decision = settle(resolve_task).await?;

    // -- Check
    assert!(
        matches!(decision, PermissionDecision::Deny { .. }),
        "a gate nobody can answer must deny, got {decision:?}"
    );
    let records = drain(&mut permission_rx);
    assert!(
        records.iter().any(|record| matches!(
            record,
            PermissionRecord::Cancelled { request_id: cancelled, .. } if *cancelled == request_id
        )),
        "the abandoned ask must settle as cancelled: {records:?}"
    );
    Ok(())
}

/// WHEN the policy resolves the call without asking, THEN no card SHALL reach
/// the surface and the resolution SHALL be narrated as auto-resolved.
#[tokio::test]
async fn test_hook_permission_resolver_channel_policy_resolution_asks_no_card() -> Result<()> {
    // -- Setup & Fixtures
    let (resolver, asks, _answers, bus) = make_channel(ask_global_with_read_allowed_config());
    let mut permission_rx = bus.dispositions().subscribe();

    // -- Exec
    let decision = resolver
        .resolve(
            ALLOW_TOOL,
            "{}",
            None,
            bus.dispositions(),
            bus.facts(),
            bus.cancel(),
        )
        .await;

    // -- Check
    assert_eq!(decision, PermissionDecision::Allow);
    assert!(
        asks.try_recv().is_err(),
        "a policy-resolved call must put no card on the surface's channel"
    );
    let records = drain(&mut permission_rx);
    assert!(
        records
            .iter()
            .any(|record| matches!(record, PermissionRecord::AutoResolved { .. })),
        "the policy resolution must be narrated as auto-resolved: {records:?}"
    );
    Ok(())
}

/// WHEN the policy asks for an edit, THEN the card SHALL carry the diff the
/// producer planned, so the surface draws the change under the question.
#[tokio::test]
async fn test_hook_permission_resolver_channel_edit_card_carries_the_preview() -> Result<()> {
    // -- Setup & Fixtures
    let tmp = tempfile::tempdir()?;
    let target = tmp.path().join("new-file.txt");
    let args = serde_json::json!({
        "path": target.to_string_lossy(),
        "mode": "apply",
        "operation": {"type": "create", "content": "hello\n"}
    })
    .to_string();
    let (resolver, asks, answers, bus) = make_channel(ask_global_with_read_allowed_config());
    let resolve_task = spawn_call(resolver, bus.clone(), "edit", &args);

    // -- Exec
    let PermissionRecord::Requested {
        request_id,
        shows_preview,
        ref preview,
        ..
    } = next_ask(asks).await?
    else {
        return Err("the ask must reach the surface as a card".into());
    };
    answers.send(PermissionRecord::Decided {
        request_id,
        decision: ProtocolPermissionDecision::Deny,
        rule_identity: "global-ask".to_string(),
    })?;
    let _decision = settle(resolve_task).await?;

    // -- Check
    assert!(shows_preview, "an edit's card always has a content slot");
    let preview = preview
        .as_deref()
        .ok_or("an edit's card carries the diff its producer planned")?;
    assert!(
        preview.contains("+hello"),
        "the card carries the content the edit would create, got {preview:?}"
    );
    Ok(())
}

/// WHEN the policy allows an edit without asking, THEN the auto-resolved record
/// SHALL carry the diff the producer computed, so the surface that folds the
/// record draws the change the interactive surface would have drawn.
#[tokio::test]
async fn test_hook_permission_resolver_channel_auto_resolved_edit_carries_the_preview() -> Result<()>
{
    // -- Setup & Fixtures
    let tmp = tempfile::tempdir()?;
    let target = tmp.path().join("new-file.txt");
    let args = serde_json::json!({
        "path": target.to_string_lossy(),
        "mode": "apply",
        "operation": {"type": "create", "content": "hello\n"}
    })
    .to_string();
    let (resolver, asks, _answers, bus) = make_channel(edit_allowed_config());
    let mut permission_rx = bus.dispositions().subscribe();

    // -- Exec
    let decision = resolver
        .resolve(
            "edit",
            &args,
            None,
            bus.dispositions(),
            bus.facts(),
            bus.cancel(),
        )
        .await;

    // -- Check
    assert_eq!(decision, PermissionDecision::Allow);
    assert!(
        asks.try_recv().is_err(),
        "a policy-resolved call must put no card on the surface's channel"
    );
    let records = drain(&mut permission_rx);
    let (shows_preview, preview) = records
        .iter()
        .find_map(|record| match record {
            PermissionRecord::AutoResolved {
                shows_preview,
                preview,
                ..
            } => Some((shows_preview, preview)),
            _ => None,
        })
        .ok_or_else(|| format!("expected an AutoResolved permission record: {records:?}"))?;
    assert!(*shows_preview, "an edit's card always has a content slot");
    let preview = preview
        .as_deref()
        .ok_or("the auto-resolved record carries the diff its producer planned")?;
    assert!(
        preview.contains("+hello"),
        "the record carries the content the edit would create, got {preview:?}"
    );
    Ok(())
}

/// WHEN the policy asks for a call whose producer computes no content, THEN the
/// card SHALL draw the summary alone: no content slot, and nothing fabricated for
/// it.
#[tokio::test]
async fn test_hook_permission_resolver_channel_card_without_a_preview_shows_the_summary_alone()
-> Result<()> {
    // -- Setup & Fixtures
    let (resolver, asks, answers, bus) = make_channel(ask_global_with_read_allowed_config());
    // A `nu` call naming no command has no card: the producer computes nothing.
    let resolve_task = spawn_call(resolver, bus.clone(), "nu", "{}");

    // -- Exec
    let PermissionRecord::Requested {
        request_id,
        shows_preview,
        ref preview,
        ..
    } = next_ask(asks).await?
    else {
        return Err("the ask must reach the surface as a card".into());
    };
    answers.send(PermissionRecord::Decided {
        request_id,
        decision: ProtocolPermissionDecision::Deny,
        rule_identity: "global-ask".to_string(),
    })?;
    let _decision = settle(resolve_task).await?;

    // -- Check
    assert!(
        !shows_preview && preview.is_none(),
        "a call that preview-computes nothing draws the summary alone"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// The policy that auto-allows an edit without a prompt.
fn edit_allowed_config() -> PermissionsConfig {
    let mut table = toml::value::Table::new();
    table.insert("*".to_string(), toml::Value::String("ask".to_string()));
    table.insert("edit".to_string(), toml::Value::String("allow".to_string()));
    PermissionsConfig::from_toml(&toml::Value::Table(table), true)
}

/// A channel resolver over fresh ends, the two ends the surface would hold, and
/// its bus.
fn make_channel(
    permissions: PermissionsConfig,
) -> (
    ChannelGatePermissionResolver,
    Receiver<PermissionRecord>,
    Sender<PermissionRecord>,
    Bus,
) {
    let bus = Bus::default();
    let (ask_tx, ask_rx) = std::sync::mpsc::channel();
    let (answer_tx, answer_rx) = std::sync::mpsc::channel();
    let resolver = ChannelGatePermissionResolver {
        channels: GateChannels::new(ask_tx, answer_rx),
        permissions: Arc::new(permissions),
        session_grants: Arc::new(StdMutex::new(SessionGrantCache::default())),
        closure_registry: Arc::new(ClosureRegistry::default()),
        mcp_registry: Arc::new(McpToolRegistry::empty()),
        // The process cwd — fine for the calls these tests gate, whose paths are
        // absolute.
        cwd: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
        previews: PluginPreviews::default(),
        turn_tools: None,
    };
    (resolver, ask_rx, answer_tx, bus)
}

/// Resolve the ask-tool call on a task of its own, so the test can answer it.
fn spawn_resolve(
    resolver: ChannelGatePermissionResolver,
    bus: Bus,
) -> tokio::task::JoinHandle<PermissionDecision> {
    spawn_call(resolver, bus, ASK_TOOL, r#"{"path":"notes.txt"}"#)
}

/// Resolve one call on a task of its own, so the test can answer the card it
/// publishes.
fn spawn_call(
    resolver: ChannelGatePermissionResolver,
    bus: Bus,
    tool_name: &str,
    arguments: &str,
) -> tokio::task::JoinHandle<PermissionDecision> {
    let tool_name = tool_name.to_string();
    let arguments = arguments.to_string();
    tokio::spawn(async move {
        resolver
            .resolve(
                &tool_name,
                &arguments,
                None,
                bus.dispositions(),
                bus.facts(),
                bus.cancel(),
            )
            .await
    })
}

/// The next record the surface is handed, or why none arrived in time.
///
/// The surface's end is a std channel, so the read runs on a blocking thread: a
/// test that blocked the runtime's own worker would stop the resolve task it is
/// waiting for.
async fn next_ask(asks: Receiver<PermissionRecord>) -> Result<PermissionRecord> {
    let mut records = next_asks(asks, 1).await?;
    records
        .pop()
        .ok_or_else(|| "the surface was handed nothing".to_string().into())
}

/// The next `count` records the surface is handed, or why they did not arrive in
/// time.
async fn next_asks(
    asks: Receiver<PermissionRecord>,
    count: usize,
) -> Result<Vec<PermissionRecord>> {
    tokio::time::timeout(
        Duration::from_secs(2),
        tokio::task::spawn_blocking(move || {
            let mut records = Vec::with_capacity(count);
            while records.len() < count {
                let Ok(record) = asks.recv() else {
                    break;
                };
                records.push(record);
            }
            records
        }),
    )
    .await
    .map_err(|_| "no record reached the surface")?
    .map_err(|err| format!("the ask thread failed: {err}").into())
}

/// Await a spawned resolve, bounded so a wedged wait fails instead of hanging.
async fn settle(
    resolve_task: tokio::task::JoinHandle<PermissionDecision>,
) -> Result<PermissionDecision> {
    tokio::time::timeout(Duration::from_secs(2), resolve_task)
        .await
        .map_err(|_| "resolve never returned")?
        .map_err(|err| format!("the resolve task panicked: {err:?}").into())
}

// endregion: --- Test Support
