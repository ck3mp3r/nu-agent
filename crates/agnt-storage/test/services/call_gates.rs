use super::*;

/// A recorded gate comes back whole: the call, its turn, the record text and
/// when it gated.
#[tokio::test]
async fn test_services_call_gates_round_trip_the_facts() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = Fixture::new()?;
    fixture.settled_turn(0).await?;
    let gate = gate_fact(0, "call-a", r#"{"Requested":{"summary":"ls"}}"#);

    // -- Exec
    fixture.call_gates().record(gate.clone()).await?;

    // -- Check
    assert_eq!(fixture.call_gates().read(SESSION).await?, vec![gate]);
    Ok(())
}

/// A call that gates a second time replaces its row: one call, one narration.
#[tokio::test]
async fn test_services_call_gates_replace_the_row_by_call() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = Fixture::new()?;
    fixture.settled_turn(0).await?;
    fixture
        .call_gates()
        .record(gate_fact(0, "call-a", r#"{"first":true}"#))
        .await?;

    // -- Exec: the same call gates again with the narration it settled with.
    let second = gate_fact(0, "call-a", r#"{"second":true}"#);
    fixture.call_gates().record(second.clone()).await?;

    // -- Check
    assert_eq!(
        fixture.call_gates().read(SESSION).await?,
        vec![second],
        "one row per call, carrying the last narration"
    );
    Ok(())
}

/// The reads are per session and in call order.
#[tokio::test]
async fn test_services_call_gates_read_one_session_in_call_order() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = Fixture::new()?;
    fixture.settled_turn(0).await?;
    fixture
        .call_gates()
        .record(gate_fact(0, "call-b", r#"{"b":true}"#))
        .await?;
    fixture
        .call_gates()
        .record(gate_fact(0, "call-a", r#"{"a":true}"#))
        .await?;

    // -- Exec
    let calls: Vec<String> = fixture
        .call_gates()
        .read(SESSION)
        .await?
        .into_iter()
        .map(|fact| fact.call)
        .collect();

    // -- Check
    assert_eq!(calls, ["call-a", "call-b"], "in call order");
    assert!(
        fixture.call_gates().read("session-other").await?.is_empty(),
        "another session holds no gate"
    );
    Ok(())
}

/// A gate whose turn is not recorded is refused: the edge is the turn's.
#[tokio::test]
async fn test_services_call_gates_refuse_a_stray_turn() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = Fixture::new()?;
    let stray = CallGateFact {
        session_id: "session-stray".to_owned(),
        ..gate_fact(0, "call-a", r#"{"a":true}"#)
    };

    // -- Exec
    let written = fixture.call_gates().record(stray).await;

    // -- Check
    assert!(written.is_err(), "the stray edge is refused");
    Ok(())
}
