use super::*;

// ---------------------------------------------------------------------------
// PolicyPermissionResolver tests
// ---------------------------------------------------------------------------

/// Test 1: PolicyPermissionResolver + explicit allow config → Allow.
#[tokio::test]
async fn policy_resolver_explicit_allow_returns_allow() {
    let resolver = make_policy(ask_global_with_read_allowed_config());
    let bus = Bus::default();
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
    assert_eq!(decision, PermissionDecision::Allow);
}

/// Test 2: PolicyPermissionResolver + explicit deny config → Deny.
#[tokio::test]
async fn policy_resolver_explicit_deny_returns_deny() {
    let resolver = make_policy(deny_all_config());
    let bus = Bus::default();
    // "some_mcp_tool" not in the allow list, and global is Deny
    let decision = resolver
        .resolve(
            ASK_TOOL,
            "{}",
            None,
            bus.dispositions(),
            bus.facts(),
            bus.cancel(),
        )
        .await;
    assert!(
        matches!(decision, PermissionDecision::Deny { .. }),
        "expected Deny, got {decision:?}"
    );
}

/// Test 3: PolicyPermissionResolver + ask config → Deny (NoOpAskHook fires, no interaction).
#[tokio::test]
async fn policy_resolver_ask_config_returns_deny_without_interaction() {
    let resolver = make_policy(ask_global_with_read_allowed_config());
    let bus = Bus::default();
    // ASK_TOOL falls through to global Ask → NoOpAskHook returns Deny
    let decision = resolver
        .resolve(
            ASK_TOOL,
            "{}",
            None,
            bus.dispositions(),
            bus.facts(),
            bus.cancel(),
        )
        .await;
    assert!(
        matches!(decision, PermissionDecision::Deny { .. }),
        "expected Deny, got {decision:?}"
    );
}

/// WHEN an `ask` decision reaches the policy resolver, THEN `NoOpAskHook`
/// resolves it `Deny` with no prompt: no `Requested` record is published, and
/// the one record the call leaves is the auto-resolution that refused it.
///
/// This is the answer a Headless run gets for a call it could not authorise on
/// the spot — nothing is handed to a surface that does not exist.
#[tokio::test]
async fn policy_resolver_ask_resolves_deny_with_no_card() -> Result<()> {
    // -- Setup & Fixtures
    let resolver = make_policy(ask_global_with_read_allowed_config());
    let bus = Bus::default();
    let mut permission_rx = bus.dispositions().subscribe();

    // -- Exec
    let decision = resolver
        .resolve(
            ASK_TOOL,
            "{}",
            None,
            bus.dispositions(),
            bus.facts(),
            bus.cancel(),
        )
        .await;

    // -- Check
    assert!(
        matches!(decision, PermissionDecision::Deny { .. }),
        "an ask decision must resolve Deny, got {decision:?}"
    );
    let records = drain(&mut permission_rx);
    assert!(
        !records
            .iter()
            .any(|record| matches!(record, PermissionRecord::Requested { .. })),
        "no card may be requested where no one can answer one: {records:?}"
    );
    assert_eq!(
        records.len(),
        1,
        "the call leaves one record and no more: {records:?}"
    );
    assert!(
        matches!(
            &records[0],
            PermissionRecord::AutoResolved {
                action: AutoResolution::Deny,
                ..
            }
        ),
        "the one record is the auto-resolution that refused the call: {records:?}"
    );
    Ok(())
}
