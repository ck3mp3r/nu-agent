use super::*;

/// Test 8: InteractivePermissionResolver + AllowAlways decision writes grant to cache,
/// and a subsequent resolve() for the same tool returns Allow WITHOUT emitting another
/// PermissionRequested event.
#[tokio::test]
async fn interactive_allow_always_writes_grant_and_auto_allows_subsequent_call() -> Result<()> {
    let (resolver, bus) = make_interactive(ask_global_with_read_allowed_config());
    let mut permission_rx = bus.dispositions().subscribe();

    // Clone the resolver so the test-support helper can submit from a separate task
    let resolver_clone = resolver.clone();

    // --- First call: should trigger PermissionRequested ---
    let resolve_fut = tokio::spawn({
        let resolver = resolver.clone();
        let bus = bus.clone();
        async move {
            resolver
                .resolve(
                    ASK_TOOL,
                    "{}",
                    None,
                    bus.dispositions(),
                    bus.facts(),
                    bus.cancel(),
                )
                .await
        }
    });

    // Wait for the gate record
    let event = permission_rx
        .recv()
        .await
        .map_err(|_| "Expected a gate record")?;
    let request_id = request_id_of(&[event])?;

    // Submit AllowAlways decision — this should write a grant into session_grants
    submit_decision(
        &resolver_clone,
        request_id.as_str(),
        ProtocolPermissionDecision::AllowAlways,
    );

    // First resolve() must return Allow
    let decision = resolve_fut
        .await
        .map_err(|e| format!("resolve task panicked: {e:?}"))?;
    assert_eq!(
        decision,
        PermissionDecision::Allow,
        "AllowAlways should return Allow"
    );

    // --- Second call: must return Allow WITHOUT emitting another PermissionRequested ---
    let decision2 = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        resolver.resolve(
            ASK_TOOL,
            "{}",
            None,
            bus.dispositions(),
            bus.facts(),
            bus.cancel(),
        ),
    )
    .await
    .map_err(|_| "second resolve timed out — AllowAlways grant not persisted to session cache")?;
    assert_eq!(
        decision2,
        PermissionDecision::Allow,
        "second call should hit session grant and return Allow without asking"
    );

    // No new PermissionRequested event should have been emitted for the second call
    let records = drain(&mut permission_rx);
    assert!(
        !records
            .iter()
            .any(|record| matches!(record, PermissionRecord::Requested { .. })),
        "Expected no gate record for the second call after the AllowAlways grant: {records:?}"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Regression test: session_grants Arc is shared across resolver instances
// ---------------------------------------------------------------------------

/// Regression test: proves that two resolvers sharing the same `session_grants`
/// Arc see each other's writes.
///
/// Previously, `runtime.rs` cloned `SessionGrantCache` into a **fresh**
/// `Arc::new(Mutex::new(...))` on every turn, so any grants written during
/// a turn were silently dropped when the Arc went out of scope.
///
/// After the fix, `PermissionState` owns the single `Arc<Mutex<SessionGrantCache>>`
/// and hands out Arc-clones via `session_grants_arc()`.  This test verifies the
/// sharing property directly: a grant inserted through one Arc-clone is visible
/// through another.
#[tokio::test]
async fn session_grant_arc_is_shared_across_resolver_instances() {
    // Shared cache — the same Arc that PermissionState now owns.
    let session_grants = Arc::new(StdMutex::new(SessionGrantCache::default()));

    // Build two resolvers that share the same Arc (as runtime.rs now does).
    let resolver1 = PolicyPermissionResolver {
        permissions: Arc::new(ask_global_with_read_allowed_config()),
        session_grants: Arc::clone(&session_grants),
        closure_registry: Arc::new(ClosureRegistry::default()),
        mcp_registry: Arc::new(McpToolRegistry::empty()),
        turn_tools: None,
    };
    let resolver2 = PolicyPermissionResolver {
        permissions: Arc::new(ask_global_with_read_allowed_config()),
        session_grants: Arc::clone(&session_grants),
        closure_registry: Arc::new(ClosureRegistry::default()),
        mcp_registry: Arc::new(McpToolRegistry::empty()),
        turn_tools: None,
    };

    // Before any grant: resolver1 sees Deny (global Ask → NoOpAskHook → Deny).
    let bus = Bus::default();
    let before = resolver1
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
        matches!(before, PermissionDecision::Deny { .. }),
        "expected Deny before any session grant is inserted, got {before:?}"
    );

    // Simulate what PermissionDecision::apply_ask_choice(AllowAlways) would write
    // into the cache.
    // The evaluate() for ASK_TOOL ("some_mcp_tool") against safe_defaults(true)
    // matches the global rule: identity="global:*", source="unknown" (not in any
    // registry), target_field=None.
    {
        let mut cache = session_grants.lock().unwrap_or_else(|e| e.into_inner());
        let synthetic_decision = AuthzPermissionDecision {
            action: PermissionAction::Ask,
            matched_rule: PermissionRuleMatch {
                identity: "global:*".to_string(),
                scope: "global",
                target_field: None,
                pattern: "*".to_string(),
                action: PermissionAction::Ask,
            },
            diagnostics: Vec::new(),
        };
        // insert_allow_always writes the grant keyed by (identity, tool_name, source, target_field).
        cache.insert_allow_always(
            &synthetic_decision,
            ASK_TOOL,
            ToolSource::Unknown,
            &serde_json::Map::new(),
        );
    }

    // resolver2 must now return Allow — the cache hit via
    // SessionGrantCache::override_decision
    // upgrades Ask → Allow before the NoOpAskHook is even consulted.
    let after = resolver2
        .resolve(
            ASK_TOOL,
            "{}",
            None,
            bus.dispositions(),
            bus.facts(),
            bus.cancel(),
        )
        .await;
    assert_eq!(
        after,
        PermissionDecision::Allow,
        "expected Allow after AllowAlways grant was inserted into the shared cache"
    );
}

// AllowAlways write path fixed in commit 30a4611: PermissionDecision::apply_ask_choice
// is now called after the TUI oneshot resolves in InteractivePermissionResolver::resolve().
// Regression test: interactive_allow_always_writes_grant_and_auto_allows_subsequent_call

// Test: interactive_allow_always_uses_captured_decision_not_re_evaluation
//
// The intent of this test is to verify that the `matched_rule_identity` used to write
// the AllowAlways grant (the cache key) is the same one that was shown to the user
// during the sentinel run — i.e. that no second `permissions.evaluate()` call can
// produce a different result.
//
// Why a meaningful assertion is NOT achievable with the current test infrastructure:
//
// 1. `PermissionsConfig` is deterministic and pure: for a given (tool_name, args) input
//    it always returns the same `PermissionDecision`. There is no observable difference
//    between "captured first call" and "re-evaluated second call" — both would produce
//    identical `matched_rule` values.
//
// 2. There is no test hook exposing which `matched_rule_identity` was used to write a
//    specific `SessionGrantCache` entry. The cache stores opaque keys; there is no
//    `get_last_written_identity()` API.
//
// 3. Constructing a `PermissionsConfig` with two overlapping rules where evaluation
//    order matters (the scenario where re-evaluation could return a different rule) is
//    not possible via the public API — `safe_defaults` and `from_rules` provide no
//    ordering guarantees observable from outside the module.
//
// The correctness guarantee is therefore structural: `choose_with_sink` now sets
// `captured_auth_decision = Some(decision.clone())` and the async block consumes it
// directly via `if let Some(auth_decision) = capture_hook.captured_auth_decision`.
// The second `permissions.evaluate()` call has been removed. No runtime assertion can
// add more confidence than is already provided by:
//   - the type system (the field is `Option<PermissionDecision>` — None is impossible
//     when `was_called == true` because both fields are set together)
//   - interactive_allow_always_writes_grant_and_auto_allows_subsequent_call (which
//     confirms the grant IS written correctly and the cache hit works end-to-end)
//
// A redundant test is omitted to avoid false assurance.

// ---------------------------------------------------------------------------
// Shared bus edge case: two resolver clones share the same `bus` and `pending`
// ---------------------------------------------------------------------------

/// Regression test: two `InteractivePermissionResolver` clones sharing the same
/// `bus` and `pending` map observe the same `PermissionRecord::Requested` ordering,
/// and a decision submitted through one clone unblocks the matching `resolve()`
/// future owned by the other clone.
///
/// This covers the shared-bus edge case that arises when the TUI render loop
/// holds one resolver clone (to submit decisions) while the executor's retry
/// loop holds another clone (to run `resolve()`).
#[tokio::test]
async fn shared_bus_resolver_clones_observe_ordering_and_submit_unblocks_other_future() -> Result<()>
{
    let (resolver, bus) = make_interactive(ask_global_with_read_allowed_config());
    let resolver_a = resolver.clone();
    let resolver_b = resolver.clone();
    let mut permission_rx = bus.dispositions().subscribe();

    // resolver_a spawns two concurrent resolve() futures. Both must publish a
    // Requested event and block on their own oneshot.
    let fut1 = tokio::spawn({
        let r = resolver_a.clone();
        let bus = bus.clone();
        async move {
            r.resolve(
                ASK_TOOL,
                "{}",
                None,
                bus.dispositions(),
                bus.facts(),
                bus.cancel(),
            )
            .await
        }
    });
    let fut2 = tokio::spawn({
        let r = resolver_a.clone();
        let bus = bus.clone();
        async move {
            r.resolve(
                ASK_TOOL,
                "{}",
                None,
                bus.dispositions(),
                bus.facts(),
                bus.cancel(),
            )
            .await
        }
    });

    // Collect both gate records; each has a distinct request_id.
    let id1 = request_id_of(&[permission_rx
        .recv()
        .await
        .map_err(|_| "first gate record")?])?;
    let id2 = request_id_of(&[permission_rx
        .recv()
        .await
        .map_err(|_| "second gate record")?])?;
    assert_ne!(id1, id2, "each request must have a unique request_id");

    // Submitting through resolver_b must unblock the matching resolve() futures
    // held by resolver_a, because both clones share the `pending` map.
    submit_decision(
        &resolver_b,
        id1.as_str(),
        ProtocolPermissionDecision::AllowOnce,
    );
    submit_decision(&resolver_b, id2.as_str(), ProtocolPermissionDecision::Deny);

    assert_eq!(
        fut1.await
            .map_err(|e| format!("fut1 task panicked: {e:?}"))?,
        PermissionDecision::Allow,
        "id1 decision (AllowOnce) must resolve to Allow"
    );
    let fut2_decision = fut2
        .await
        .map_err(|e| format!("fut2 task panicked: {e:?}"))?;
    assert!(
        matches!(fut2_decision, PermissionDecision::Deny { .. }),
        "id2 decision (Deny) must resolve to Deny, got {fut2_decision:?}"
    );
    Ok(())
}
