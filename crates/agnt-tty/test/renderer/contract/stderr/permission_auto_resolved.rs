//! The stderr renderer's `permission_auto_resolved` line.
//!
//! An auto-resolve is the ordinary outcome of a gate with no one to ask, so the
//! row prints only when the action is a refusal: an allow is already stated by the
//! call's own settled row, and a row per allowed call would be noise.

use super::super::super::StderrUiRenderer;
use super::{mocha_theme, tier_of};
use crate::renderer::{RenderInput, UiRenderer};
use agnt_kernel::{AutoResolution, PermissionRecord, SessionRecord};

use crate::policy::{ContentTier, UiPolicy, Verbosity};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// An auto-resolved record for `rule_identity` under `action`.
fn auto_resolved(
    rule_identity: &str,
    action: AutoResolution,
    reason: Option<&str>,
) -> SessionRecord {
    SessionRecord::Permission(PermissionRecord::AutoResolved {
        rule_identity: rule_identity.to_string(),
        action,
        reason: reason.map(str::to_string),
        call_id: None,
        shows_preview: false,
        preview: None,
    })
}

/// Draw `records` through a plain renderer whose policy is `ui_policy` and answer
/// its output.
fn draw(ui_policy: UiPolicy, records: &[SessionRecord]) -> Result<String> {
    let mut bytes = Vec::<u8>::new();
    {
        let mut renderer = StderrUiRenderer::new(&mut bytes, ui_policy, false, mocha_theme());
        for record in records {
            renderer.draw(RenderInput::Record(record));
        }
        renderer.flush();
    }
    Ok(String::from_utf8(bytes)?)
}

/// The policy of a run with no suppression and no body gate closed.
fn loud(bodies: bool) -> UiPolicy {
    UiPolicy {
        quiet: false,
        verbosity: Verbosity::Normal,
        tier: tier_of(bodies),
    }
}

/// WHEN an auto-resolved action is an allow, THEN the renderer prints no row: the
/// allowed call's own settled row is the only trace.
#[test]
fn permission_auto_resolved_allow_is_silent() -> Result<()> {
    // -- Setup & Fixtures
    let records = [auto_resolved("tool:read", AutoResolution::Allow, None)];

    // -- Exec
    let out = draw(loud(true), &records)?;

    // -- Check
    assert!(
        out.is_empty(),
        "an allow auto-resolve draws no row: {out:?}"
    );
    Ok(())
}

/// WHEN an auto-resolved action is a denial, THEN the row prints with the rule
/// identity and the reason the record carries: the refusal is the one case no
/// other row states.
#[test]
fn permission_auto_resolved_deny_prints_the_refusal() -> Result<()> {
    // -- Setup & Fixtures
    let reason = "Permission denied by rule 'global:*' (scope: global)";
    let records = [auto_resolved(
        "global:*",
        AutoResolution::Deny,
        Some(reason),
    )];

    // -- Exec
    let out = draw(loud(true), &records)?;

    // -- Check
    assert!(
        out.contains("permission auto-resolved: rule=global:* action=deny reason="),
        "the refusal names the rule and the action: {out:?}"
    );
    assert!(
        out.contains(reason),
        "the refusal carries the reason: {out:?}"
    );
    Ok(())
}

/// WHEN the gate publishes one allow then one denial, THEN only the denial's row
/// prints: the suppression is per record, not per run.
#[test]
fn a_denial_prints_between_silent_allows() -> Result<()> {
    // -- Setup & Fixtures
    let records = [
        auto_resolved("tool:read", AutoResolution::Allow, None),
        auto_resolved("global:*", AutoResolution::Deny, Some("denied")),
        auto_resolved("tool:nu", AutoResolution::Allow, None),
    ];

    // -- Exec
    let out = draw(loud(true), &records)?;

    // -- Check
    let rows: Vec<&str> = out.lines().collect();
    assert_eq!(rows.len(), 1, "one row for the one denial: {rows:?}");
    assert!(
        rows.first().is_some_and(|row| row.contains("action=deny")),
        "the surviving row is the refusal: {rows:?}"
    );
    Ok(())
}

/// WHEN `-q` is given, THEN even the refusal prints nothing: the quiet override
/// wins over the row's own rule.
#[test]
fn quiet_silences_the_refusal_too() -> Result<()> {
    // -- Setup & Fixtures
    let records = [auto_resolved(
        "global:*",
        AutoResolution::Deny,
        Some("denied"),
    )];

    // -- Exec
    let out = draw(
        UiPolicy {
            quiet: true,
            verbosity: Verbosity::Quiet,
            tier: ContentTier::Bodies,
        },
        &records,
    )?;

    // -- Check
    assert!(out.is_empty(), "quiet mode prints no row: {out:?}");
    Ok(())
}
