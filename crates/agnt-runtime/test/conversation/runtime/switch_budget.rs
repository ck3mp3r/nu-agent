//! The persona switch's write into the shared tool budget handle: a persona cap
//! reaches the value a registered tool reads on its next call.

use std::sync::atomic::Ordering;

use super::harness::*;
use super::switch_support::*;
use super::switching::{PLAIN_PERSONA, REVIEWER_PERSONA};
use super::*;
use crate::conversation::state::provider::ProviderState;
use crate::protocol::model_switching::ModelSwitching;

/// A persona switch writes the persona's `max_tool_result_bytes` into the shared
/// tool budget handle, so the next tool call reads the new cap.
#[tokio::test]
async fn switch_agent_writes_max_tool_result_bytes_into_the_tool_budget() -> Result<()> {
    // -- Setup & Fixtures
    let temp_dir = tempfile::tempdir()?;
    let provider = BuildCountingProvider::new(ProviderState::new(runtime_config(), None));
    let mut runtime = assemble_for_switch(provider, text_model("unused"), &temp_dir)?;
    write_persona_at(temp_dir.path(), "reviewer", REVIEWER_PERSONA)?;
    let budget = runtime.tool_budget.clone();

    // -- Exec
    runtime
        .switch_agent("reviewer")
        .await
        .map_err(|e| format!("switch_agent should succeed: {e}"))?;

    // -- Check
    assert_eq!(
        budget.text_bytes.load(Ordering::Relaxed),
        1234,
        "the switch must write the persona's byte cap into the shared handle"
    );
    Ok(())
}

/// A persona that states no `max_tool_result_bytes` leaves the shared handle
/// unchanged.
#[tokio::test]
async fn switch_agent_without_max_tool_result_bytes_leaves_the_tool_budget() -> Result<()> {
    // -- Setup & Fixtures
    let temp_dir = tempfile::tempdir()?;
    let provider = BuildCountingProvider::new(ProviderState::new(runtime_config(), None));
    let mut runtime = assemble_for_switch(provider, text_model("unused"), &temp_dir)?;
    write_persona_at(temp_dir.path(), "plain", PLAIN_PERSONA)?;
    let budget = runtime.tool_budget.clone();
    budget.set_text_bytes(777);

    // -- Exec
    runtime
        .switch_agent("plain")
        .await
        .map_err(|e| format!("switch_agent should succeed: {e}"))?;

    // -- Check
    assert_eq!(
        budget.text_bytes.load(Ordering::Relaxed),
        777,
        "an absent persona field must leave the handle unchanged"
    );
    Ok(())
}
