//! The surface's preview-refresh trigger: a debounced resize and a theme commit
//! each ask the session to re-render the cards the transcript tracks, and the
//! answers land on their own entries.
//!
//! The producer is the runtime's; these cases pin the surface's half — when it
//! asks, which calls it names, and where an answer lands.

use super::*;

use crate::interaction::input::{TerminalEvent, TerminalResize};
use crate::interaction::reducer::RenderInput;
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::ir::ToolName;
use agnt_runtime::plugin::{DisplayContext, PendingPreview, PreviewRefresher};
use agnt_runtime::protocol::events::{
    PermissionRecord, RequestId, SessionId, SessionLifecycle, SessionRecord, ToolCall, ToolOutcome,
    ToolRecord,
};
use agnt_runtime::tools::handler::ToolSource;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The terminal the coordinator starts on.
const COLUMNS: u16 = 80;
const ROWS: u16 = 24;

// region:    --- Fixtures

/// The arguments the pending call carries.
const ARGUMENTS: &str = r#"{"content":"graph; a-->b"}"#;

/// The tool the pending call names: one whose plugin declares `redraw`.
const TOOL: &str = "write_diagram";

/// The card the gate drew, before any refresh.
const GATE_CARD: &str = "graph; a-->b";

/// A coordinator over a fresh display context and a refresher the runtime does
/// not back: these cases pin the surface's half of the trigger.
fn coordinator() -> RuntimeCoordinator {
    RuntimeCoordinator::from_display(
        COLUMNS,
        ROWS,
        None,
        DisplayContext::default(),
        PreviewRefresher::default(),
    )
}

/// Fold one record through the surface's reducer, as the loop does.
fn fold(coordinator: &mut RuntimeCoordinator, record: SessionRecord) -> bool {
    coordinator.reduce_render_input(RenderInput::Record(&record))
}

/// The call the fixtures use.
fn diagram_call() -> ToolCall {
    ToolCall::new(ToolName(TOOL.to_string()), ToolSource::Unknown, ARGUMENTS)
}

/// Open a session, then start the call and hand it the gate's card: the state a
/// pending card sits in while the user decides.
fn open_pending_card(coordinator: &mut RuntimeCoordinator) -> ToolCall {
    let call = diagram_call();
    fold(
        coordinator,
        SessionRecord::Session(SessionLifecycle::Switched {
            from: Some(SessionId::new("sess-0000000000000001")),
            to: SessionId::new("sess-0000000000000002"),
        }),
    );
    fold(
        coordinator,
        SessionRecord::Tool(ToolRecord::Started { call: call.clone() }),
    );
    fold(
        coordinator,
        SessionRecord::Permission(PermissionRecord::Requested {
            request_id: RequestId::mint(),
            call: call.clone(),
            mode: None,
            rule_identity: "tool:write_diagram".to_string(),
            scope: "tool".to_string(),
            target_field: None,
            pattern: "*".to_string(),
            summary: String::new(),
            shows_preview: true,
            preview: Some(GATE_CARD.to_string()),
        }),
    );
    call
}

/// The text the call's entry draws in its card slot.
fn card_text(coordinator: &RuntimeCoordinator) -> Option<String> {
    let tool = coordinator
        .state
        .transcript
        .entries()
        .iter()
        .find_map(|entry| match entry {
            TranscriptEntry::Tool(tool) => Some(tool),
            _ => None,
        })?;
    let display = tool.preview.as_ref()?;
    Some(
        display
            .project_lines()
            .iter()
            .map(|line| {
                line.spans
                    .iter()
                    .map(|span| span.text.as_str())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN the terminal resizes, THE surface SHALL ask for the pending cards only
/// once the burst settles; a second resize inside the window SHALL push the
/// deadline out, and the trigger SHALL be spent once it fires.
#[test]
fn test_runtime_coordinator_resize_debounces_the_preview_refresh() -> Result<()> {
    // -- Setup & Fixtures
    let mut coordinator = coordinator();
    let call = open_pending_card(&mut coordinator);
    let armed_at = Instant::now();

    // -- Exec: a resize arms the deadline, and the first check is inside it.
    coordinator.handle_terminal_event(TerminalEvent::Resize(TerminalResize {
        columns: 120,
        rows: ROWS,
    }));
    let early = coordinator.take_due_preview_refresh(armed_at + Duration::from_millis(10));
    coordinator.handle_terminal_event(TerminalEvent::Resize(TerminalResize {
        columns: 132,
        rows: ROWS,
    }));
    let settled = coordinator.take_due_preview_refresh(armed_at + Duration::from_secs(1));
    let spent = coordinator.take_due_preview_refresh(armed_at + Duration::from_secs(2));

    // -- Check
    assert_eq!(
        early, None,
        "a resize must not ask while the burst is still settling"
    );
    let settled = settled.ok_or("a settled resize must ask for the pending cards")?;
    assert_eq!(
        settled,
        vec![PendingPreview::new(call.id().as_str(), TOOL, ARGUMENTS)],
        "the request must name the open call with its own name and arguments"
    );
    assert_eq!(spent, None, "a fired trigger must not fire again");
    Ok(())
}

/// WHEN the theme changes, THE surface SHALL ask for the pending cards at once:
/// nothing is settling, so the commit is the deadline.
#[test]
fn test_runtime_coordinator_theme_commit_refreshes_the_pending_cards() -> Result<()> {
    // -- Setup & Fixtures
    let mut coordinator = coordinator();
    let call = open_pending_card(&mut coordinator);

    // -- Exec
    coordinator.set_theme(ThemeName::Dracula);
    let asked = coordinator.take_due_preview_refresh(Instant::now());

    // -- Check
    let asked = asked.ok_or("a theme commit must ask for the pending cards at once")?;
    assert_eq!(
        asked,
        vec![PendingPreview::new(call.id().as_str(), TOOL, ARGUMENTS)],
        "the request must name the open call"
    );
    Ok(())
}

/// WHEN the runtime answers a refresh, THE surface SHALL replace that call's
/// card, and SHALL do so whether the call still waits at the gate or has since
/// settled: a settled card follows the terminal like an open one.
#[test]
fn test_runtime_coordinator_refreshed_preview_lands_on_the_open_and_settled_card() -> Result<()> {
    // -- Setup & Fixtures: the open card, and a refresh answer for it.
    let mut coordinator = coordinator();
    let call = open_pending_card(&mut coordinator);
    let before = card_text(&coordinator).ok_or("the gate must have given the call a card")?;

    // -- Exec: the answer lands, then the call settles and a later trigger asks
    // again.
    let changed = coordinator.apply_preview_refreshes(vec![(
        call.id().as_str().to_string(),
        "graph; a-->b @ 120".to_string(),
    )]);
    let refreshed = card_text(&coordinator);
    fold(
        &mut coordinator,
        SessionRecord::Tool(ToolRecord::Completed {
            call: call.clone(),
            outcome: ToolOutcome::Success {
                text: "{}".to_string(),
            },
            elapsed_millis: Some(5),
        }),
    );
    coordinator.set_theme(ThemeName::Nord);
    let after_settle = coordinator.take_due_preview_refresh(Instant::now());
    let settled_changed = coordinator.apply_preview_refreshes(vec![(
        call.id().as_str().to_string(),
        "graph; a-->b @ 140".to_string(),
    )]);
    let settled_card = card_text(&coordinator);

    // -- Check
    assert!(changed, "an answer for the open call must change its card");
    let refreshed = refreshed.ok_or("the refreshed card must be drawn")?;
    assert!(
        refreshed.contains("@ 120") && refreshed != before,
        "the refreshed content must replace the gate's card: {refreshed:?}"
    );
    let after_settle =
        after_settle.ok_or("a settled call must be asked for on a later theme change")?;
    assert_eq!(
        after_settle,
        vec![PendingPreview::new(call.id().as_str(), TOOL, ARGUMENTS)],
        "the request must name the settled call with its own name and arguments"
    );
    assert!(
        settled_changed,
        "an answer for a settled call must change its card"
    );
    let settled_card = settled_card.ok_or("the settled row must keep its card")?;
    assert!(
        settled_card.contains("@ 140"),
        "the settled answer must replace the card in place: {settled_card:?}"
    );
    Ok(())
}

/// WHEN a resize settles, THE surface SHALL name a tracked call that has since
/// settled, with the arguments that call's own entry holds, and THE answer SHALL
/// land on that row's preview.
#[test]
fn test_runtime_coordinator_settled_call_redraws_on_resize_from_its_entry_arguments() -> Result<()>
{
    // -- Setup & Fixtures: the card the gate drew, and the call settled after it.
    let mut coordinator = coordinator();
    let call = open_pending_card(&mut coordinator);
    let gate_card = card_text(&coordinator).ok_or("the gate must have given the call a card")?;
    fold(
        &mut coordinator,
        SessionRecord::Tool(ToolRecord::Completed {
            call: call.clone(),
            outcome: ToolOutcome::Success {
                text: "{}".to_string(),
            },
            elapsed_millis: Some(5),
        }),
    );

    // -- Exec: a resize burst settles, the surface names the call, and the
    // runtime's answer arrives.
    coordinator.handle_terminal_event(TerminalEvent::Resize(TerminalResize {
        columns: 120,
        rows: ROWS,
    }));
    let asked = coordinator.take_due_preview_refresh(Instant::now() + Duration::from_secs(1));
    let changed = coordinator.apply_preview_refreshes(vec![(
        call.id().as_str().to_string(),
        "graph; a-->b @ 120".to_string(),
    )]);
    let redrawn = card_text(&coordinator);

    // -- Check
    let asked = asked.ok_or("a settled call must be named on a settled resize")?;
    assert_eq!(
        asked,
        vec![PendingPreview::new(call.id().as_str(), TOOL, ARGUMENTS)],
        "the request must name the settled call with its own name and arguments"
    );
    assert!(changed, "the settled answer must change the row's preview");
    let redrawn = redrawn.ok_or("the settled row must keep its card")?;
    assert!(
        redrawn.contains("@ 120") && redrawn != gate_card,
        "the settled card must be re-derived, not left as drawn: {redrawn:?}"
    );
    Ok(())
}

/// IF a settled call's refresh answers nothing, THEN THE row SHALL keep its last
/// card: the runtime names no content, so the fold has nothing to land.
#[test]
fn test_runtime_coordinator_settled_card_keeps_its_last_card_when_nothing_answers() -> Result<()> {
    // -- Setup & Fixtures: a settled call already carrying a refreshed card.
    let mut coordinator = coordinator();
    let call = open_pending_card(&mut coordinator);
    let _ = coordinator.apply_preview_refreshes(vec![(
        call.id().as_str().to_string(),
        "graph; a-->b @ 120".to_string(),
    )]);
    fold(
        &mut coordinator,
        SessionRecord::Tool(ToolRecord::Completed {
            call: call.clone(),
            outcome: ToolOutcome::Success {
                text: "{}".to_string(),
            },
            elapsed_millis: Some(5),
        }),
    );
    let last_card = card_text(&coordinator).ok_or("the settled row must carry its card")?;

    // -- Exec: the re-render answers nothing, then an answer names a call the
    // surface never tracked.
    let changed = coordinator.apply_preview_refreshes(Vec::new());
    let untracked = coordinator.apply_preview_refreshes(vec![(
        "no-such-call".to_string(),
        "graph; c-->d".to_string(),
    )]);
    let after = card_text(&coordinator);

    // -- Check
    assert!(
        !changed,
        "a refresh that answered nothing must change no card"
    );
    assert!(
        !untracked,
        "an answer for a call the surface never tracked must change no card"
    );
    assert_eq!(
        after.as_deref(),
        Some(last_card.as_str()),
        "the row must keep its last card"
    );
    Ok(())
}

// endregion: --- Tests
