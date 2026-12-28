//! Tool-permission fact tests: the family ordinal and the bus round trip.

use crate::bus::{
    ActiveModel, CommandFacts, FactRecord, Facts, McpServerUsability, PermissionGate,
    ToolPermissionAction, ToolPermissionRow, WorkerPhase,
};
use crate::records::Usage;
use crate::test_support::Result;

/// A row for `name`, with the action and visibility the drawer reads.
fn row(name: &str, action: ToolPermissionAction, visible: bool) -> ToolPermissionRow {
    ToolPermissionRow {
        name: name.to_string(),
        action,
        visible,
    }
}

/// One record of every fact family that existed before the tool-permission
/// family: the ordinals these carry are the replay order a snapshot keeps.
fn existing_fact_records() -> Vec<FactRecord> {
    vec![
        FactRecord::WorkerPhase(WorkerPhase::Idle),
        FactRecord::PermissionGate(PermissionGate::Idle),
        FactRecord::SessionUsage(Usage {
            input_tokens: 0,
            output_tokens: 0,
            total_tokens: None,
            reasoning_tokens: None,
            cost: None,
            cost_complete: true,
        }),
        FactRecord::ActiveModelIdentity(ActiveModel::new("provider/model")),
        FactRecord::ActiveAgentIdentity("agent".to_string()),
        FactRecord::ActivePersonaIcon(None),
        FactRecord::ContextWindowMaxTokens(Some(1)),
        FactRecord::McpServerState {
            server: "server".to_string(),
            state: McpServerUsability::Enabled,
            error: None,
        },
        FactRecord::McpVisibleToolTotal(0),
        FactRecord::McpVisibleToolCount {
            server: "server".to_string(),
            count: 0,
        },
        FactRecord::McpVisibleToolNames {
            server: "server".to_string(),
            names: Vec::new(),
        },
        FactRecord::CommandAvailability(CommandFacts::default()),
        FactRecord::PluginLoaded {
            name: "plugin".to_string(),
            version: "1.0.0".to_string(),
            capabilities: Vec::new(),
            tools: Vec::new(),
            commands: Vec::new(),
        },
        FactRecord::PluginSkipped {
            name: "plugin".to_string(),
            error: "skipped".to_string(),
        },
    ]
}

/// The tool-permission family keeps one key across identical rows, and that key
/// is the next ordinal with no instance part: every earlier family keeps its
/// own ordinal, so a snapshot's replay order leaves the existing families first.
#[test]
fn test_tool_permissions_fact_key_is_fourteen_and_own_family() -> Result<()> {
    // -- Setup & Fixtures
    let rows = vec![
        row("read", ToolPermissionAction::Allow, true),
        row("bash", ToolPermissionAction::Ask, true),
        row("write", ToolPermissionAction::Deny, false),
    ];
    let first = FactRecord::ToolPermissions { rows: rows.clone() };
    let second = FactRecord::ToolPermissions { rows };

    // -- Exec
    let first_key = first.family_key();
    let second_key = second.family_key();

    // -- Check
    assert_eq!(
        first_key, second_key,
        "two reads of identical rows must land in one family"
    );
    assert_eq!(
        first_key,
        (14, None),
        "the tool-permission family is ordinal 14 and carries no instance"
    );
    for existing in existing_fact_records() {
        assert_ne!(
            first_key,
            existing.family_key(),
            "the tool-permission family must not collide with {existing:?}"
        );
    }
    Ok(())
}

/// A published tool-permission fact arrives through the bus carrying the same
/// rows in the same order, so a panel draws what the runtime evaluated.
#[tokio::test]
async fn test_tool_permissions_fact_round_trip_holds_rows_in_order() -> Result<()> {
    // -- Setup & Fixtures
    let facts = Facts::new();
    let mut rx = facts.subscribe();
    let rows = vec![
        row("read", ToolPermissionAction::Allow, true),
        row("bash", ToolPermissionAction::Ask, true),
        row("write", ToolPermissionAction::Deny, false),
    ];

    // -- Exec
    facts.publish(FactRecord::ToolPermissions { rows: rows.clone() })?;
    drop(facts);
    let delivered = rx.recv().await?;

    // -- Check
    let FactRecord::ToolPermissions {
        rows: delivered_rows,
    } = delivered
    else {
        return Err(format!("the delivered record must be ToolPermissions: {delivered:?}").into());
    };
    assert_eq!(
        delivered_rows, rows,
        "the delivered record must hold the published rows in order"
    );
    Ok(())
}
