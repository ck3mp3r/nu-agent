//! The gate narration's stored form: the facts a settle keeps, with the
//! rendered preview stripped, round-tripping through its text.

use crate::records::{AutoResolution, PermissionDecision, PermissionRecord, RequestId, ToolCall};
use crate::test_support::Result;

/// A request as the live gate narrates it: every fact, with the rendered
/// preview the drawer shows.
fn requested(call: &ToolCall) -> PermissionRecord {
    PermissionRecord::Requested {
        request_id: RequestId::from_minted("perm-0000000000000001"),
        call: call.clone(),
        rule_identity: "tool:nu".to_string(),
        scope: "tool".to_string(),
        pattern: "nu".to_string(),
        target_field: None,
        mode: Some("ask".to_string()),
        summary: "ls".to_string(),
        shows_preview: true,
        preview: Some("ls".to_string()),
    }
}

/// WHEN a card-bearing record is stored, THE stored form SHALL keep its facts
/// and drop the rendered preview; WHEN a record narrates no card, THE stored
/// form SHALL be absent.
#[test]
fn test_records_stored_form_strips_the_preview_and_keeps_the_facts() -> Result<()> {
    // -- Setup & Fixtures
    let call = ToolCall::new("nu", crate::ToolSource::Builtin, r#"{"command":"ls"}"#);
    let auto = PermissionRecord::AutoResolved {
        rule_identity: "tool:nu".to_string(),
        action: AutoResolution::Allow,
        reason: None,
        call_id: Some(call.id().clone()),
        shows_preview: true,
        preview: Some("ls".to_string()),
    };

    // -- Exec
    let stored_requested = requested(&call).stored_form();
    let stored_auto = auto.stored_form();
    let narration_only = [
        PermissionRecord::Decided {
            request_id: RequestId::from_minted("perm-0000000000000002"),
            decision: PermissionDecision::Deny,
            rule_identity: "tool:nu".to_string(),
        }
        .stored_form(),
        PermissionRecord::TimedOut {
            request_id: RequestId::from_minted("perm-0000000000000003"),
        }
        .stored_form(),
        PermissionRecord::Ignored {
            request_id: RequestId::from_minted("perm-0000000000000004"),
            reason: "superseded".to_string(),
        }
        .stored_form(),
        PermissionRecord::Cancelled {
            request_id: RequestId::from_minted("perm-0000000000000005"),
            rule_identity: "tool:nu".to_string(),
        }
        .stored_form(),
    ];

    // -- Check
    let Some(PermissionRecord::Requested {
        preview,
        shows_preview,
        summary,
        ..
    }) = stored_requested
    else {
        return Err("the request keeps a stored form".into());
    };
    assert_eq!(preview, None, "the rendered preview is stripped");
    assert!(shows_preview, "the card flag is a fact, so it stays");
    assert_eq!(summary, "ls", "the question is a fact, so it stays");
    let Some(PermissionRecord::AutoResolved { preview, .. }) = stored_auto else {
        return Err("the auto-resolution keeps a stored form".into());
    };
    assert_eq!(preview, None, "the rendered preview is stripped");
    assert!(
        narration_only.iter().all(Option::is_none),
        "the variants that narrate no card have no stored form: {narration_only:?}"
    );
    Ok(())
}

/// WHEN a stored record's text is parsed again, THE facts SHALL come back equal,
/// and the call's identity SHALL be the one it was constructed from: the id is
/// derived again on read, never stored.
#[test]
fn test_records_permission_record_round_trips_through_its_stored_text() -> Result<()> {
    // -- Setup & Fixtures
    let call = ToolCall::new("edit", crate::ToolSource::Builtin, r#"{"path":"a.rs"}"#);
    let record = PermissionRecord::Requested {
        request_id: RequestId::from_minted("perm-0000000000000007"),
        call: call.clone(),
        rule_identity: "tool:edit".to_string(),
        scope: "tool".to_string(),
        pattern: "edit".to_string(),
        target_field: Some("path".to_string()),
        mode: None,
        summary: "edit a.rs".to_string(),
        shows_preview: true,
        preview: Some("--- a/a.rs\n+++ b/a.rs\n".to_string()),
    };
    let stored = record
        .stored_form()
        .ok_or("the request keeps a stored form")?;

    // -- Exec
    let text = serde_json::to_string(&stored)?;
    let parsed: PermissionRecord = serde_json::from_str(&text)?;

    // -- Check
    assert_eq!(parsed, stored, "the facts round-trip whole");
    assert!(
        text.contains(r#""source":"builtin""#),
        "the call's source is a stored fact: {text}"
    );
    assert!(
        !text.contains(r#""id""#),
        "the derived call id is never stored: {text}"
    );
    let PermissionRecord::Requested { call: read, .. } = &parsed else {
        return Err("the parsed record is the request".into());
    };
    assert_eq!(
        read.id(),
        call.id(),
        "the id is derived again from the same identity"
    );
    Ok(())
}
