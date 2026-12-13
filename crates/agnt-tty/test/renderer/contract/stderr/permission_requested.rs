use super::*;

/// The `Requested` row is derived from the call the record carries: the tool
/// label is the call's display name, and the source is this drawer's label for
/// the enum. The record carries no rendered text at all.
#[test]
fn permission_requested_derives_tool_and_source_from_the_call()
-> core::result::Result<(), Box<dyn std::error::Error>> {
    // -- Setup & Fixtures
    let record = SessionRecord::Permission(PermissionRecord::Requested {
        request_id: RequestId::from_minted("perm-0000000000000001"),
        call: ToolCall::new("nu", ToolSource::Builtin, r#"{"command":"ls"}"#),
        rule_identity: "permissions.nu".to_string(),
        scope: "tool".to_string(),
        pattern: "ls*".to_string(),
        target_field: Some("command".to_string()),
        mode: Some("ask".to_string()),
        summary: r#"{"command":"ls"}"#.to_string(),
        shows_preview: false,
        preview: None,
    });

    // -- Exec
    let mut bytes = Vec::<u8>::new();
    {
        let mut renderer = StderrUiRenderer::new(
            &mut bytes,
            UiPolicy {
                quiet: false,
                verbosity: Verbosity::Normal,
                tier: ContentTier::Bodies,
            },
            false,
            mocha_theme(),
        );
        draw(&mut renderer, record);
        renderer.flush();
    }

    // -- Check
    let loud = String::from_utf8(bytes)?;
    assert!(
        loud.contains(
            "permission requested: request_id=perm-0000000000000001 tool=nu(command=ls) source=builtin rule=permissions.nu summary={\"command\":\"ls\"}"
        ),
        "the row must spell the label and the source from the call; got: {loud}"
    );
    Ok(())
}
