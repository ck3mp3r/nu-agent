//! Replayed preview parity: a replayed row draws the card its live fold drew.
//!
//! A card is a drawer derivation of the call's own data, never a
//! producer-rendered payload. The live gate attaches it from a gate record;
//! a replayed call has no gate record, so the replay lane derives it from the
//! call alone. These tests pin the lane whose card the call's own data carries
//! (a `nu` command) byte for byte, the lane whose card only the producer can
//! supply (an `edit` diff) as the documented asymmetry, and the replay window's
//! boundary.
use super::*;

// region:    --- Fixtures

use crate::interaction::reducer::{RenderInput, reduce};
use agnt_render::tool_view::ToolView;
use agnt_render::transcript::entry::ToolEntry;
use agnt_render::transcript::ir::{ContentKind, DisplaySection};
use agnt_runtime::protocol::events::{
    LifecycleEvent, PermissionRecord, RequestId, SessionId, SessionLifecycle, ToolCall, ToolOutcome,
};
use agnt_runtime::tools::handler::ToolSource;

/// An `edit` call as the model writes it: the path and the search/replace
/// operation. The diff the card shows is planned against the file on disk, so
/// these arguments are not the card.
const EDIT_ARGS: &str = r#"{"path":"a.rs","operation":{"type":"search_replace","search":"old line","replacement":"new line"}}"#;
const EDIT_DIFF: &str = "--- a/a.rs\n+++ b/a.rs\n@@ -1 +1 @@\n-old line\n+new line\n";

/// A `nu` call: the command the card shows IS its arguments.
const NU_ARGS: &str = r#"{"command":"ls | select name"}"#;

/// A plugin tool's call: the name parses to no builtin, so the drawer routes it to
/// `ToolKind::Other`. The data mirrors the `mermaid` fixture
/// (`crates/agnt-runtime/test/plugin/fixtures/plugins/mermaid/mermaid/mod.nu`):
/// this crate cannot import another crate's `test/` tree, so the shapes the script
/// produces are constants here, and the script itself stays pinned by
/// agnt-runtime's `SCENARIOS` contract tests.
const PLUGIN_TOOL: &str = "write_diagram";
const PLUGIN_ARGS: &str = r#"{"content":"graph TD; a-->b","path":"diagram.md"}"#;

/// The terminal text the fixture's `write_diagram_preview` answers for
/// `PLUGIN_ARGS`: one row per line, in the script's own columns.
const PLUGIN_PREVIEW: &str = "graph TD\nnodes: a, b\nedges:\n  a --> b";

/// The `{ result, display }` answer `write_diagram` gives, already stringified as
/// the host persists it: the `display` field carries the same text the preview
/// rendered.
const PLUGIN_RESULT: &str =
    r#"{"result":"wrote diagram.md","display":"graph TD\nnodes: a, b\nedges:\n  a --> b"}"#;

fn call(name: &str, arguments: &str) -> ToolCall {
    ToolCall::new(
        name.to_string(),
        agnt_runtime::tools::handler::ToolSource::Builtin,
        arguments,
    )
}

fn started(name: &str, arguments: &str) -> SessionRecord {
    SessionRecord::Tool(ToolRecord::Started {
        call: call(name, arguments),
    })
}

fn completed(name: &str, arguments: &str, result: &str) -> SessionRecord {
    SessionRecord::Tool(ToolRecord::Completed {
        call: call(name, arguments),
        outcome: ToolOutcome {
            status: ToolStatus::Success,
            text: result.to_string(),
            message: None,
            kind: None,
        },
    })
}

/// The gate record a prompted call narrates: the call itself plus the content
/// only the producer can supply. A `nu` card needs no content.
fn gate(name: &str, arguments: &str, preview: Option<&str>) -> SessionRecord {
    SessionRecord::Permission(PermissionRecord::Requested {
        request_id: RequestId::mint(),
        call: ToolCall::new(name, ToolSource::Builtin, arguments),
        rule_identity: format!("tool:{name}"),
        scope: "tool".to_string(),
        pattern: name.to_string(),
        target_field: None,
        mode: Some("apply".to_string()),
        summary: name.to_string(),
        shows_preview: true,
        preview: preview.map(str::to_string),
    })
}

/// The session switch that opens the replay window.
fn switched() -> SessionRecord {
    SessionRecord::Session(SessionLifecycle::Switched {
        from: None,
        to: SessionId::new("switched-to"),
    })
}

/// The first live turn after a replay batch: it ends the window.
fn first_live_turn() -> LifecycleEvent {
    LifecycleEvent::TurnStarted {
        prompt: "next question".to_string(),
        task_id: None,
    }
}

// endregion: --- Fixtures

// region:    --- Support

/// Fold one record through the reducer, discarding the effects it produces —
/// the live lane's drain, so the two folds differ in nothing but the records.
fn fold(state: &mut AppState, record: &SessionRecord) {
    let cancel_controller = CancelController::default();
    reduce(state, RenderInput::Record(record), None);
    state.discard_pending_events(&cancel_controller);
    while state.take_next_launch_request().is_some() {}
}

/// The tool row one call produced.
fn tool_row<'a>(state: &'a AppState, name: &str) -> Result<&'a ToolEntry> {
    state
        .transcript
        .entries()
        .iter()
        .find_map(|entry| match entry {
            TranscriptEntry::Tool(tool) if tool.call.name.0 == name => Some(tool),
            _ => None,
        })
        .ok_or_else(|| format!("should have the {name} row").into())
}

/// The card a row carries, cloned so the comparison is not a borrow dance.
fn preview_of(state: &AppState, name: &str) -> Result<Option<Display>> {
    Ok(tool_row(state, name)?.preview.clone())
}

/// The one section a diff display carries.
fn diff_section(display: &Display) -> Result<&DisplaySection> {
    let [section] = display.sections.as_slice() else {
        return Err("a diff display carries exactly one section".into());
    };
    Ok(section)
}

/// The section shape a diff over `a.rs` must have, so a card and a completion
/// body are compared as data and not as rendered text.
fn diff_section_of(diff: &str) -> DisplaySection {
    DisplaySection {
        label: None,
        kind: ContentKind::Diff {
            language: "diff".to_string(),
            path: "a.rs".to_string(),
        },
        content: diff.to_string(),
        stats: None,
    }
}

/// The one section a display carries, whatever the display draws.
fn only_section(display: &Display) -> Result<&DisplaySection> {
    let [section] = display.sections.as_slice() else {
        return Err("the display carries exactly one section".into());
    };
    Ok(section)
}

/// The section shape a plugin's own rendering must have: preformatted terminal
/// text, no language and no highlight.
fn verbatim_section_of(text: &str) -> DisplaySection {
    DisplaySection {
        label: None,
        kind: ContentKind::Verbatim,
        content: text.to_string(),
        stats: None,
    }
}

/// The live lane: each call starts, its gate record attaches the card, and its
/// completion lands.
fn live_fold(edit_result_text: &str) -> AppState {
    let mut live = AppState::default();
    fold(&mut live, &started("edit", EDIT_ARGS));
    fold(&mut live, &gate("edit", EDIT_ARGS, Some(EDIT_DIFF)));
    fold(&mut live, &started("nu", NU_ARGS));
    fold(&mut live, &gate("nu", NU_ARGS, Some("ls | select name")));
    fold(&mut live, &completed("edit", EDIT_ARGS, edit_result_text));
    fold(&mut live, &completed("nu", NU_ARGS, "alpha\nbeta"));
    live
}

/// The replay lane as the store and the boundary project it: the switch opens
/// the window, the replayed log carries each call's start, the gate record the
/// boundary filled from the stored facts, and its completion; the first live turn
/// closes the window.
fn replayed_fold(edit_result_text: &str) -> AppState {
    let mut replayed = AppState::default();
    fold(&mut replayed, &switched());
    fold(&mut replayed, &started("edit", EDIT_ARGS));
    fold(&mut replayed, &gate("edit", EDIT_ARGS, None));
    fold(
        &mut replayed,
        &completed("edit", EDIT_ARGS, edit_result_text),
    );
    fold(&mut replayed, &started("nu", NU_ARGS));
    fold(
        &mut replayed,
        &gate("nu", NU_ARGS, Some("ls | select name")),
    );
    fold(&mut replayed, &completed("nu", NU_ARGS, "alpha\nbeta"));
    let turn = first_live_turn();
    reduce(&mut replayed, RenderInput::Lifecycle(&turn), None);
    replayed
}

/// The live lane for the plugin call: the call starts, its gate record attaches
/// the card the plugin's `preview` command rendered, and its completion lands with
/// the `{ result, display }` text the host persisted.
fn live_plugin_fold() -> AppState {
    let mut live = AppState::default();
    fold(&mut live, &started(PLUGIN_TOOL, PLUGIN_ARGS));
    fold(
        &mut live,
        &gate(PLUGIN_TOOL, PLUGIN_ARGS, Some(PLUGIN_PREVIEW)),
    );
    fold(
        &mut live,
        &completed(PLUGIN_TOOL, PLUGIN_ARGS, PLUGIN_RESULT),
    );
    live
}

/// The replay lane as the store and the boundary project it: the switch opens
/// the window, the replayed log carries the call's start, the gate record the
/// boundary filled from the stored facts, and its completion; the first live turn
/// closes the window.
fn replayed_plugin_fold() -> AppState {
    let mut replayed = AppState::default();
    fold(&mut replayed, &switched());
    fold(&mut replayed, &started(PLUGIN_TOOL, PLUGIN_ARGS));
    fold(
        &mut replayed,
        &gate(PLUGIN_TOOL, PLUGIN_ARGS, Some(PLUGIN_PREVIEW)),
    );
    fold(
        &mut replayed,
        &completed(PLUGIN_TOOL, PLUGIN_ARGS, PLUGIN_RESULT),
    );
    let turn = first_live_turn();
    reduce(&mut replayed, RenderInput::Lifecycle(&turn), None);
    replayed
}

// endregion: --- Support

// region:    --- Parity

/// WHEN a `nu` call folds, THE live row SHALL carry the card the producer computed
/// from the call's arguments and shipped in the gate record, and THE replayed row
/// SHALL carry the same card: the boundary re-extracts the command from the stored
/// arguments, so every lane is handed content and the drawer never reads them.
#[test]
fn test_state_hydration_replay_preview_nu_card_is_producer_content() -> Result<()> {
    // -- Setup & Fixtures
    let edit_result_text = edit_result("a.rs", EDIT_DIFF);

    // -- Exec
    let live = live_fold(&edit_result_text);
    let replayed = replayed_fold(&edit_result_text);

    // -- Check: the live card is the command the record carries, rendered as the
    // nu code block.
    let live_nu = preview_of(&live, "nu")?.ok_or("should have the live nu card")?;
    assert!(
        display_text(&live_nu).contains("ls | select name"),
        "the card carries the command the record names"
    );

    // -- Check: the drawer never reads the call's arguments for content, so the
    // replayed card is the record's — the command the boundary extracted, drawn as
    // the same nu code block the live gate drew.
    assert_eq!(
        call("nu", NU_ARGS).preview_body(None),
        None,
        "a nu card needs the producer's content, never the arguments"
    );
    let replayed_nu = preview_of(&replayed, "nu")?.ok_or("the replayed nu row carries its card")?;
    assert_eq!(
        replayed_nu, live_nu,
        "the replayed nu card is the live card, byte for byte"
    );

    // -- Check: both rows settle at the persisted verdict. A `nu` call draws no
    // completion body.
    assert_eq!(tool_row(&replayed, "nu")?.status, ItemStatus::Done);
    assert_eq!(tool_row(&live, "nu")?.status, ItemStatus::Done);
    assert!(
        tool_row(&replayed, "nu")?.result.is_none(),
        "a nu call draws no completion body"
    );
    Ok(())
}

/// WHEN a replayed `edit` call folds, THE live row SHALL show the diff the
/// producer planned and THE replayed row SHALL derive no card: the boundary plans
/// no diff for a builtin `edit`, and the drawer never fabricates one. Both rows
/// SHALL settle with the completion body the persisted result carries.
#[test]
fn test_state_hydration_replay_preview_edit_card_is_producer_content() -> Result<()> {
    // -- Setup & Fixtures
    let edit_result_text = edit_result("a.rs", EDIT_DIFF);

    // -- Exec
    let live = live_fold(&edit_result_text);
    let replayed = replayed_fold(&edit_result_text);

    // -- Check: the live card is the planned diff, drawn over the call's path.
    let live_edit = preview_of(&live, "edit")?.ok_or("should have the live edit card")?;
    assert_eq!(
        diff_section(&live_edit)?,
        &diff_section_of(EDIT_DIFF),
        "the live card carries the planned diff"
    );

    // -- Check: the replayed row draws none — the boundary plans no diff for a
    // builtin `edit`, and a derivation from the call alone has nothing to draw.
    assert_eq!(
        call("edit", EDIT_ARGS).preview_body(None),
        None,
        "an edit card needs the producer's content"
    );
    assert_eq!(
        preview_of(&replayed, "edit")?,
        None,
        "the replayed edit row carries no card"
    );

    // -- Check: both rows settle with the same completion body, derived from the
    // persisted result the store kept.
    for (label, state) in [("live", &live), ("replayed", &replayed)] {
        let row = tool_row(state, "edit")?;
        assert_eq!(
            row.status,
            ItemStatus::Done,
            "{label}: the persisted verdict"
        );
        let body = row
            .result
            .as_ref()
            .ok_or("should have the completion body")?;
        assert_eq!(
            diff_section(body)?,
            &diff_section_of(EDIT_DIFF),
            "{label}: the completion body carries the applied diff"
        );
    }
    Ok(())
}

/// WHEN a replayed plugin call folds, THE row SHALL settle at the persisted verdict
/// with the result body its live fold drew — the `{ result, display }` text is the
/// persisted result, so the derivation loses nothing on the way through the store —
/// and SHALL carry the card its live fold drew: the boundary re-runs the plugin's
/// `preview` over the stored arguments, and that answer is the record's content.
#[test]
fn test_state_hydration_replay_result_parity_for_a_plugin_tool() -> Result<()> {
    // -- Exec
    let live = live_plugin_fold();
    let replayed = replayed_plugin_fold();

    // -- Check: the live card is the preview command's own rendering, drawn
    // verbatim — the plugin's columns, not the drawer's.
    let live_card = preview_of(&live, PLUGIN_TOOL)?.ok_or("should have the live plugin card")?;
    assert_eq!(
        only_section(&live_card)?,
        &verbatim_section_of(PLUGIN_PREVIEW),
        "the live card carries the plugin's rendering"
    );

    // -- Check: the replayed card is the live card, byte for byte: the render is a
    // pure function of the stored arguments, so re-running it answers the same
    // text.
    let replayed_card = preview_of(&replayed, PLUGIN_TOOL)?
        .ok_or("the boundary's re-render is the record's content, and it draws")?;
    assert_eq!(
        replayed_card, live_card,
        "the replayed card is the live card, byte for byte"
    );
    assert_eq!(
        only_section(&replayed_card)?,
        &verbatim_section_of(PLUGIN_PREVIEW),
        "the replayed card draws the plugin's own rendering"
    );

    // -- Check: the completion body is the same in both lanes, byte for byte: the
    // persisted result carries the `display` field the body derives from.
    for (label, state) in [("live", &live), ("replayed", &replayed)] {
        let row = tool_row(state, PLUGIN_TOOL)?;
        assert_eq!(
            row.status,
            ItemStatus::Done,
            "{label}: the persisted verdict"
        );
        let body = row
            .result
            .as_ref()
            .ok_or("should have the completion body")?;
        assert_eq!(
            only_section(body)?,
            &verbatim_section_of(PLUGIN_PREVIEW),
            "{label}: the body carries the `display` field, drawn verbatim"
        );
    }

    // -- Check: the drawer never fabricates the card from the call's arguments —
    // the content arrives in the record, and only the boundary's re-run produces
    // it.
    assert_eq!(
        call(PLUGIN_TOOL, PLUGIN_ARGS).preview_body(None),
        None,
        "a plugin card needs the preview command's content"
    );
    Ok(())
}

// endregion: --- Parity
