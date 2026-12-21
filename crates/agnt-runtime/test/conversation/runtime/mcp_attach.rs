use super::harness::*;
use super::*;

use std::collections::{BTreeMap, BTreeSet};

use crate::bus::{FactRecord, McpServerUsability};
use crate::conversation::test_helpers::mcp_tool;
use crate::protocol::McpManagement;
use crate::tools::mcp::runtime::McpRuntime;

/// WHEN a connect batch attaches through the management seam, THEN the runtime
/// SHALL publish the per-server facts a surface folds: the tool names and
/// count of the servers that came up, and one row per server with its state.
#[tokio::test]
async fn attaching_a_batch_publishes_the_per_server_facts() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = make_runtime(text_model("unused"))?;
    let mut facts = fixture.runtime.bus_handle().facts().subscribe();

    let batch = McpRuntime::new(
        vec![],
        BTreeSet::from(["k8s".to_string()]),
        vec![mcp_tool("k8s", "k8s__list_pods", "list_pods")],
        BTreeMap::from([("gh".to_string(), "connect timed out".to_string())]),
    );

    // -- Exec
    fixture
        .runtime
        .attach_mcp_connect_batch(batch)
        .map_err(|e| format!("the attach must not error: {e}"))?;

    // -- Check: the facts reach a subscriber on the runtime's bus.
    let mut published = Vec::new();
    while let Ok(fact) = facts.try_recv() {
        published.push(fact);
    }
    assert!(
        published.contains(&FactRecord::McpVisibleToolTotal(1)),
        "the total must count the attached tool"
    );
    assert!(published.contains(&FactRecord::McpVisibleToolCount {
        server: "k8s".to_string(),
        count: 1,
    }));
    assert!(published.contains(&FactRecord::McpVisibleToolNames {
        server: "k8s".to_string(),
        names: vec!["k8s__list_pods".to_string()],
    }));

    // -- Check: each server of the batch reports its own state.
    assert!(published.contains(&FactRecord::McpServerState {
        server: "k8s".to_string(),
        state: McpServerUsability::Enabled,
        error: None,
    }));
    assert!(published.contains(&FactRecord::McpServerState {
        server: "gh".to_string(),
        state: McpServerUsability::Failed,
        error: Some("connect timed out".to_string()),
    }));
    Ok(())
}
