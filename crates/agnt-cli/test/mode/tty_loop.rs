//! The TTY loop's mode side: what applying a confirmed picker row answers the
//! loop.

use agnt_runtime::orchestrator::events::UiRequest;
use agnt_runtime::protocol::events::{PromptRecord, PromptStamps, SessionRecord};
use agnt_runtime::protocol::model_switching::ModelSwitching;
use agnt_runtime::session::management::SessionPersistence;
use agnt_tty::policy::{ContentTier, UiPolicy, Verbosity};
use agnt_tty::{LoopStatus, SwitchReport};

use super::*;

use crate::mode::tty::TtyModeOptions;
use crate::mode::tty_loop::apply_selection;
use crate::mode::tty_loop::location::SessionLocation;

// region:    --- Fixtures

/// A runtime whose three switches answer with the outcomes it holds, and whose active
/// identities move when one applies.
struct SwitchRuntime {
    model: core::result::Result<(String, Option<u64>), String>,
    agent: core::result::Result<String, String>,
    attach: core::result::Result<Vec<SessionRecord>, String>,
    session_id: Option<String>,
    active_model: String,
    active_agent: Option<String>,
}

impl Default for SwitchRuntime {
    fn default() -> Self {
        Self {
            model: Err("this session switches no model".to_string()),
            agent: Err("this session switches no agent".to_string()),
            attach: Err("this session attaches nothing".to_string()),
            session_id: None,
            active_model: "test/model".to_string(),
            active_agent: None,
        }
    }
}

impl ModelSwitching for SwitchRuntime {
    async fn switch_model(
        &mut self,
        _model_spec: &str,
    ) -> core::result::Result<(String, Option<u64>), String> {
        let answer = self.model.clone()?;
        self.active_model.clone_from(&answer.0);
        Ok(answer)
    }

    async fn switch_agent(&mut self, _agent_name: &str) -> core::result::Result<String, String> {
        let identity = self.agent.clone()?;
        self.active_agent = Some(identity.clone());
        Ok(identity)
    }

    fn active_model_identity(&self) -> String {
        self.active_model.clone()
    }

    fn active_agent_identity(&self) -> Option<&str> {
        self.active_agent.as_deref()
    }

    fn max_context_tokens(&self) -> Option<u64> {
        None
    }
}

impl SessionPersistence for SwitchRuntime {
    async fn attach_session(
        &mut self,
        _session_id: &str,
    ) -> core::result::Result<Vec<SessionRecord>, String> {
        self.attach.clone()
    }

    fn current_session_id(&self) -> Option<&str> {
        self.session_id.as_deref()
    }
}

/// The surface a mode paints at, without a terminal: no escape, full content.
fn options() -> TtyModeOptions {
    TtyModeOptions {
        ui_policy: UiPolicy {
            quiet: false,
            verbosity: Verbosity::Normal,
            tier: ContentTier::Bodies,
        },
        is_terminal: false,
        theme_name: agnt_render::ThemeName::default(),
    }
}

/// One stored prompt: a row an attached transcript carries.
fn stored_prompt(text: &str) -> SessionRecord {
    SessionRecord::Prompt(PromptRecord {
        text: text.to_string(),
        stamps: PromptStamps::default(),
        task_id: None,
    })
}

/// The one answer the loop was handed.
fn report(rx: &std::sync::mpsc::Receiver<SwitchReport>) -> Result<SwitchReport> {
    rx.try_recv()
        .map_err(|err| format!("the loop was handed no answer: {err}").into())
}

/// Where the session runs, as a mode that read no working directory knows it.
///
/// A switch moves the identity the session runs as, never the directory it runs in,
/// so the fixture holds no location at all.
fn location() -> SessionLocation {
    SessionLocation::read(None)
}

// endregion:    --- Fixtures

// region:    --- Tests

/// WHEN a confirmed model row applies, THEN the loop is handed the identity now
/// active, so the row it paints names the model the next turn will use.
#[tokio::test]
async fn test_mode_tty_loop_apply_selection_answers_the_active_model() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = SwitchRuntime {
        model: Ok(("anthropic/claude-sonnet-4".to_string(), Some(200_000))),
        ..SwitchRuntime::default()
    };
    let (tx, rx) = std::sync::mpsc::channel::<SwitchReport>();
    let request = UiRequest::SwitchModel {
        spec: "anthropic/claude-sonnet-4".to_string(),
    };

    // -- Exec
    apply_selection(&mut runtime, &options(), request, &tx, &location()).await;

    // -- Check
    assert_eq!(
        report(&rx)?,
        SwitchReport::Model(Ok(LoopStatus::new("anthropic/claude-sonnet-4", None)))
    );
    Ok(())
}

/// WHEN a confirmed agent row applies, THEN the loop is handed the persona now
/// active.
#[tokio::test]
async fn test_mode_tty_loop_apply_selection_answers_the_active_agent() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = SwitchRuntime {
        agent: Ok("reviewer".to_string()),
        ..SwitchRuntime::default()
    };
    let (tx, rx) = std::sync::mpsc::channel::<SwitchReport>();
    let request = UiRequest::SwitchAgent {
        name: "reviewer".to_string(),
    };

    // -- Exec
    apply_selection(&mut runtime, &options(), request, &tx, &location()).await;

    // -- Check
    assert_eq!(
        report(&rx)?,
        SwitchReport::Agent(Ok(LoopStatus::new(
            "test/model",
            Some("reviewer".to_string())
        )))
    );
    Ok(())
}

/// WHEN a confirmed session row attaches, THEN the loop is handed that session's
/// transcript, so the user reads what they are now talking into; the identity the
/// store resolved is the log's, and the status line names it.
#[tokio::test]
async fn test_mode_tty_loop_apply_selection_repaints_the_attached_session() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = SwitchRuntime {
        attach: Ok(vec![stored_prompt("the plan")]),
        session_id: Some("sess-7".to_string()),
        ..SwitchRuntime::default()
    };
    let (tx, rx) = std::sync::mpsc::channel::<SwitchReport>();
    let request = UiRequest::SwitchSession {
        id: "sess".to_string(),
    };

    // -- Exec
    apply_selection(&mut runtime, &options(), request, &tx, &location()).await;

    // -- Check
    let SwitchReport::Session(Ok(attached)) = report(&rx)? else {
        return Err("the attach must be answered as the session it made".into());
    };
    assert!(
        attached
            .transcript
            .iter()
            .any(|row| row.contains("╎ the plan")),
        "the attached session's transcript is painted: {:?}",
        attached.transcript
    );
    Ok(())
}

/// WHEN a switch applies nothing, THEN the loop is handed the reason, so the row
/// it paints says why the pick did not take.
#[tokio::test]
async fn test_mode_tty_loop_apply_selection_answers_the_failure_reason() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = SwitchRuntime::default();
    let (tx, rx) = std::sync::mpsc::channel::<SwitchReport>();
    let request = UiRequest::SwitchSession {
        id: "sess-gone".to_string(),
    };

    // -- Exec
    apply_selection(&mut runtime, &options(), request, &tx, &location()).await;

    // -- Check
    assert_eq!(
        report(&rx)?,
        SwitchReport::Session(Err("this session attaches nothing".to_string()))
    );
    Ok(())
}

/// WHEN the loop emits a request that is no switch, THEN nothing is handed back:
/// the loop answered that row itself, and there is no outcome to paint.
#[tokio::test]
async fn test_mode_tty_loop_apply_selection_ignores_a_request_it_does_not_switch() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = SwitchRuntime::default();
    let (tx, rx) = std::sync::mpsc::channel::<SwitchReport>();
    let request = UiRequest::ToggleMcp {
        server: "fs".to_string(),
        enable: true,
    };

    // -- Exec
    apply_selection(&mut runtime, &options(), request, &tx, &location()).await;

    // -- Check
    assert!(
        rx.try_recv().is_err(),
        "a request this mode does not apply leaves no row to paint"
    );
    Ok(())
}

// endregion:    --- Tests
