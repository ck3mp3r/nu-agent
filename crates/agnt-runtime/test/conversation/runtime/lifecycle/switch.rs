use super::super::harness::*;
use super::super::*;

use crate::session::management::{SessionPersistence, SessionState};

/// WHEN the session changes, THE hook's trigger input SHALL NOT describe the
/// session just left: neither the last reported token count nor a store-dead
/// latch survives the switch.
#[tokio::test]
async fn session_switch_drops_the_previous_sessions_threshold_inputs() -> Result<()> {
    // -- Setup & Fixtures: a metered usage and a latch recorded under another
    // session.
    let mut fixture = make_runtime(text_model("unused"))?;
    fixture
        .runtime
        .meter
        .record_request(rig::conversation::MessageId::default());
    fixture
        .runtime
        .meter
        .record_usage(rig::completion::Usage::new().input_tokens(500_000));
    fixture.runtime.store_latch.latch("dead");
    assert!(
        fixture.runtime.meter.anchor().is_some(),
        "the fixture must hold a metered usage for the switch to drop"
    );

    // -- Exec
    fixture.runtime.clear_session();

    // -- Check: a conversation under the threshold can no longer fire a
    // decision from the previous session's usage.
    assert!(
        fixture.runtime.meter.anchor().is_none(),
        "the previous session's metered usage must not survive the switch"
    );
    assert!(
        fixture.runtime.store_latch.refusal().is_none(),
        "the previous session's store latch must not survive the switch"
    );
    Ok(())
}

/// WHEN the runtime attaches to another session, THE hook's trigger input
/// SHALL NOT describe the session just left — the attach is a switch too.
#[tokio::test]
async fn attach_session_drops_the_previous_sessions_threshold_inputs() -> Result<()> {
    // -- Setup & Fixtures: a metered usage and a latch recorded under another
    // session.
    let mut fixture = make_runtime(text_model("unused"))?;
    let previous = fixture
        .runtime
        .final_session_id
        .clone()
        .ok_or("fixture must start attached to a session")?;
    fixture
        .runtime
        .meter
        .record_request(rig::conversation::MessageId::default());
    fixture
        .runtime
        .meter
        .record_usage(rig::completion::Usage::new().input_tokens(500_000));
    fixture.runtime.store_latch.latch("dead");
    assert!(
        fixture.runtime.meter.anchor().is_some(),
        "the fixture must hold a metered usage for the attach to drop"
    );

    // -- Exec
    fixture.runtime.attach_session("attached-session").await?;

    // -- Check
    assert_ne!(
        fixture.runtime.final_session_id.as_deref(),
        Some(previous.as_str()),
        "the attach must move the runtime to the new session"
    );
    assert!(
        fixture.runtime.meter.anchor().is_none(),
        "the previous session's metered usage must not survive the attach"
    );
    assert!(
        fixture.runtime.store_latch.refusal().is_none(),
        "the previous session's store latch must not survive the attach"
    );
    Ok(())
}
