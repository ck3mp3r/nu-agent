use super::super::harness::*;
use super::super::*;

#[tokio::test]
async fn accessors_report_the_constructed_runtime_state() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = make_runtime(text_model("unused"))?;

    // -- Exec
    let spawned = fixture.runtime.spawn(async { 7u8 }).await?;

    // -- Check
    assert_eq!(spawned, 7);
    assert_eq!(fixture.runtime.provider_name(), "mock");
    assert_eq!(fixture.runtime.model(), "mock-model");
    assert!(fixture.runtime.startup_plugin_config().is_none());
    assert_eq!(fixture.runtime.agent_identity(), Some("test-agent"));
    assert_eq!(
        fixture.runtime.persona_body_len(),
        Some("persona body".len())
    );
    assert_eq!(fixture.runtime.mcp_caller_cwd(), Some(fixture.root()));
    assert!(fixture.runtime.mcp_lifecycle_projection().is_empty());
    assert!(fixture.runtime.available_agent_summaries().is_empty());
    assert!(fixture.runtime.interactive_pending_arc().is_none());
    Ok(())
}

#[tokio::test]
async fn interactive_pending_arc_clones_the_shared_map() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = make_runtime(text_model("unused"))?;
    let pending: PendingPermissions =
        std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new()));
    fixture.runtime.interactive_pending = Some(std::sync::Arc::clone(&pending));

    // -- Exec
    let cloned = fixture.runtime.interactive_pending_arc();

    // -- Check
    let cloned = cloned.ok_or("interactive mode must expose the pending map")?;
    assert!(
        std::sync::Arc::ptr_eq(&cloned, &pending),
        "the accessor must clone the same shared map"
    );
    Ok(())
}
