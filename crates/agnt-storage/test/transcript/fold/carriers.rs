//! The records that carry no transcript content: the session lifecycle, the gate
//! narration, and the permission answers fold to no row.

use super::support::*;
use super::*;

use agnt_kernel::{PermissionRecord, RequestId, SessionId, SessionLifecycle, ToolSource};

// region:    --- Tests

/// The records that carry no transcript content fold to no row: the session
/// lifecycle, the gate narration, and the permission answers.
#[test]
fn test_transcript_fold_carrier_records_draw_no_row() -> Result<()> {
    // -- Setup & Fixtures
    let log = [
        SessionRecord::Session(SessionLifecycle::Started {
            session_id: SessionId::new(SESSION),
            hydrated: false,
        }),
        SessionRecord::Permission(PermissionRecord::Requested {
            request_id: RequestId::mint(),
            call: ToolCall::new("edit", ToolSource::Unknown, "{}"),
            rule_identity: "global:*".to_owned(),
            scope: "global".to_owned(),
            pattern: "*".to_owned(),
            target_field: None,
            mode: None,
            summary: "allow this call?".to_owned(),
            shows_preview: false,
            preview: None,
        }),
        SessionRecord::Permission(PermissionRecord::Cancelled {
            request_id: RequestId::mint(),
            rule_identity: "global:*".to_owned(),
        }),
        SessionRecord::Session(SessionLifecycle::Ended {
            session_id: SessionId::new(SESSION),
        }),
    ];

    // -- Exec
    let records = log.transcript_rows(SESSION);

    // -- Check
    assert!(
        records.is_empty(),
        "a carrier record SHALL fold to no row: {records:?}"
    );
    Ok(())
}

// endregion: --- Tests
