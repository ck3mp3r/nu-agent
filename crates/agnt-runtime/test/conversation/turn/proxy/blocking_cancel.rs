//! The blocking tool seam under `FilteredToolProxy`: a body that runs off the
//! worker's poll still observes the cancel the proxy answers on.

use super::*;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use agnt_kernel::bus::{CancelEvent, CancelTx};
use serde_json::Value as JsonValue;

use crate::tools::handler::builtin_tool::{
    BlockingTool, CancelProbe, ToolBudget, make_blocking_tool, make_grammar_tool,
};
use crate::tools::handler::tree_sitter::{GrammarStores, GrammarTool};
use crate::tools::handler::{ErrorRecord, ToolErrorKind};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The longest the fake body keeps polling before it answers on its own.
const BODY_DEADLINE: Duration = Duration::from_secs(2);

/// The gap between two polls of the probe.
const POLL_GAP: Duration = Duration::from_millis(10);

/// How long the proxy may take to answer once the cancel is published.
const PROXY_WINDOW: Duration = Duration::from_millis(500);

/// How long the running body may take to see the cancel.
const PROBE_WINDOW: Duration = Duration::from_millis(100);

// region:    --- Tests

/// A cancel published once the body runs reaches the proxy inside the proxy
/// window and while the body still polls, and the answer is the proxy's own:
/// a body that answered would carry its own sentence.
#[tokio::test]
async fn blocking_tool_proxy_answers_cancelled_while_the_body_runs() -> Result<()> {
    // -- Setup & Fixtures
    let token = "fake_blocking_proxy_cancel";
    let harness = register_harness(token);
    let bus = Bus::default();
    let toolset = fake_toolset(token, &bus)?;
    let args = call_args(token);
    let mut context = rig::tool::ToolContext::new();

    // -- Exec
    let mut call = Box::pin(toolset.execute(token, args.as_str(), &mut context));
    tokio::select! {
        _ = harness.started.notified() => {}
        answer = &mut call => {
            return Err(format!("the call must not answer before the cancel: {answer:?}").into());
        }
    }
    let published_at = Instant::now();
    let _ = bus.cancel().send(CancelEvent::Requested).await;
    let answer = tokio::time::timeout(PROXY_WINDOW, &mut call)
        .await
        .map_err(|_| "the proxy must answer inside the proxy window")?;
    let answered_after = published_at.elapsed();

    // -- Check
    let error = answer
        .error()
        .ok_or("a cancelled call must answer an error")?;
    assert_eq!(
        error.kind(),
        rig::tool::ToolErrorKind::Cancelled,
        "the proxy must answer rig's cancelled kind, got: {error}"
    );
    assert!(
        error.message().contains("tool call cancelled"),
        "the answer must be the proxy's own, not the body's, got: {}",
        error.message()
    );
    assert!(
        answered_after < PROXY_WINDOW,
        "the proxy must answer within {} ms of the publish, took {} ms",
        PROXY_WINDOW.as_millis(),
        answered_after.as_millis()
    );
    assert!(
        !harness.finished(),
        "the proxy must answer while the body still runs"
    );
    harness.release();
    unregister_harness(token);
    Ok(())
}

/// A cancel published once a grammar tool's body runs reaches the proxy inside
/// the proxy window and while the body still polls: the grammar maker runs the
/// body off the worker's poll under its own probe, the way the blocking maker
/// does.
#[tokio::test]
async fn grammar_tool_proxy_answers_cancelled_while_the_body_runs() -> Result<()> {
    // -- Setup & Fixtures
    let token = "fake_grammar_proxy_cancel";
    let harness = register_harness(token);
    let bus = Bus::default();
    let toolset = fake_grammar_toolset(token, &bus)?;
    let args = call_args(token);
    let mut context = rig::tool::ToolContext::new();

    // -- Exec
    let mut call = Box::pin(toolset.execute(token, args.as_str(), &mut context));
    tokio::select! {
        _ = harness.started.notified() => {}
        answer = &mut call => {
            return Err(format!("the call must not answer before the cancel: {answer:?}").into());
        }
    }
    let published_at = Instant::now();
    let _ = bus.cancel().send(CancelEvent::Requested).await;
    let answer = tokio::time::timeout(PROXY_WINDOW, &mut call)
        .await
        .map_err(|_| "the proxy must answer inside the proxy window")?;
    let answered_after = published_at.elapsed();

    // -- Check
    let error = answer
        .error()
        .ok_or("a cancelled call must answer an error")?;
    assert_eq!(
        error.kind(),
        rig::tool::ToolErrorKind::Cancelled,
        "the proxy must answer rig's cancelled kind, got: {error}"
    );
    assert!(
        error.message().contains("tool call cancelled"),
        "the answer must be the proxy's own, not the body's, got: {}",
        error.message()
    );
    assert!(
        answered_after < PROXY_WINDOW,
        "the proxy must answer within {} ms of the publish, took {} ms",
        PROXY_WINDOW.as_millis(),
        answered_after.as_millis()
    );
    assert!(
        !harness.finished(),
        "the proxy must answer while the body still runs"
    );
    harness.release();
    unregister_harness(token);
    Ok(())
}

/// The running body's own probe sees the cancel inside the probe window, and
/// the call after the first true answers true too.
#[tokio::test]
async fn blocking_tool_body_probe_sees_the_cancel_within_the_window() -> Result<()> {
    // -- Setup & Fixtures
    let token = "fake_blocking_probe";
    let harness = register_harness(token);
    let bus = Bus::default();
    let toolset = fake_toolset(token, &bus)?;
    let args = call_args(token);
    let mut context = rig::tool::ToolContext::new();

    // -- Exec
    let mut call = Box::pin(toolset.execute(token, args.as_str(), &mut context));
    tokio::select! {
        _ = harness.started.notified() => {}
        answer = &mut call => {
            return Err(format!("the call must not answer before the cancel: {answer:?}").into());
        }
    }
    let published_at = Instant::now();
    let _ = bus.cancel().send(CancelEvent::Requested).await;
    tokio::time::timeout(BODY_DEADLINE, harness.recorded.notified())
        .await
        .map_err(|_| "the body's probe must record the answers it saw")?;
    let stopped_at = harness
        .stopped_at()
        .ok_or("the body must record the instant its probe first said stop")?;
    let answers = harness.answers();
    harness.release();

    // -- Check
    let seen_after = stopped_at.duration_since(published_at);
    assert!(
        seen_after < PROBE_WINDOW,
        "the body must see the cancel within {} ms of the publish, took {} ms",
        PROBE_WINDOW.as_millis(),
        seen_after.as_millis()
    );
    assert_eq!(
        answers,
        vec![true, true],
        "the probe must answer true on the call that saw the cancel and on the one after it"
    );
    unregister_harness(token);
    Ok(())
}

/// A probe answers false while no cancel is published, then true on the call
/// that observes the cancel and on every later call.
#[tokio::test]
async fn cancel_probe_answers_false_until_a_cancel_then_true() -> Result<()> {
    // -- Setup & Fixtures
    let cancel = CancelTx::new("test", 8);
    let probe = CancelProbe::new(&cancel);

    // -- Exec & Check
    assert!(
        !probe.stop(),
        "a probe with no cancel published must answer false"
    );
    cancel
        .send(CancelEvent::Requested)
        .await
        .map_err(|error| format!("the cancel must reach the probe: {error}"))?;
    assert!(
        probe.stop(),
        "the probe must answer true once a cancel is published"
    );
    assert!(
        probe.stop(),
        "the probe must keep answering true on every later call"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Fixtures

/// The arguments the call carries: the token the fake body reads its harness
/// through.
fn call_args(token: &str) -> String {
    serde_json::json!({ "token": token }).to_string()
}

/// The definition the fake tool is registered and proxied with.
fn fake_definition(token: &str) -> Result<ToolDefinition> {
    Ok(ToolDefinition {
        annotations: crate::types::ToolAnnotations::default(),
        name: ToolName::new(token)?,
        description: "blocking fake".to_string(),
        parameters: serde_json::json!({ "type": "object" }),
    })
}

/// Register the fake blocking tool behind a fresh tool server, and wrap it in
/// the proxy the turn executes against.
fn fake_toolset(token: &str, bus: &Bus) -> Result<rig::tool::ToolSet> {
    let tool = make_blocking_tool::<FakeBlockingTool>(
        fake_definition(token)?,
        std::env::temp_dir(),
        test_budget(20_000),
        bus.cancel(),
    );
    proxied_toolset(token, bus, tool)
}

/// Register the fake grammar tool behind a fresh tool server, and wrap it in
/// the proxy the turn executes against.
fn fake_grammar_toolset(token: &str, bus: &Bus) -> Result<rig::tool::ToolSet> {
    let tool = make_grammar_tool::<FakeGrammarTool>(
        fake_definition(token)?,
        std::env::temp_dir(),
        test_budget(20_000),
        bus.cancel(),
        Arc::new(GrammarStores::default()),
    );
    proxied_toolset(token, bus, tool)
}

/// The budget handle a registered fake tool reads: `max_bytes` text cap, the
/// image caps at the config defaults.
fn test_budget(max_bytes: usize) -> ToolBudget {
    ToolBudget::from_config(&crate::config::Config {
        max_tool_result_bytes: Some(max_bytes),
        ..crate::config::Config::default()
    })
}

/// Publish `tool` behind a fresh tool server and wrap it in the proxy the turn
/// executes against.
fn proxied_toolset(
    token: &str,
    bus: &Bus,
    tool: rig::tool::DynamicTool,
) -> Result<rig::tool::ToolSet> {
    let handle = rig::tool::server::ToolServer::new().run();
    handle.add_dynamic_tool(tool);
    let proxy = FilteredToolProxy {
        tool_name: ToolName::new(token)?,
        tool_definition: fake_definition(token)?,
        handle,
        bus: bus.clone(),
    };
    let mut toolset = rig::tool::ToolSet::default();
    toolset.add_dynamic_tool(proxy.into_dynamic_tool());
    Ok(toolset)
}

// endregion: --- Fixtures

// region:    --- Test Support

/// What one fake run reports back to the test that started it.
struct Harness {
    /// Signalled once the body runs.
    started: tokio::sync::Notify,
    /// Signalled once the body has recorded its two answers.
    recorded: tokio::sync::Notify,
    /// The instant the probe first said stop.
    stopped_at: Mutex<Option<Instant>>,
    /// The answers of the call that saw the cancel and of the one after it.
    answers: Mutex<Vec<bool>>,
    /// Opened by the test once it has read what it needs, so the body can end.
    released: AtomicBool,
    /// Set by the body as the run ends.
    finished: AtomicBool,
}

impl Harness {
    fn new() -> Self {
        Self {
            started: tokio::sync::Notify::new(),
            recorded: tokio::sync::Notify::new(),
            stopped_at: Mutex::new(None),
            answers: Mutex::new(Vec::new()),
            released: AtomicBool::new(false),
            finished: AtomicBool::new(false),
        }
    }

    fn record(&self, stopped_at: Instant, answers: [bool; 2]) {
        *self
            .stopped_at
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = Some(stopped_at);
        *self
            .answers
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = answers.to_vec();
    }

    fn stopped_at(&self) -> Option<Instant> {
        *self
            .stopped_at
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    fn answers(&self) -> Vec<bool> {
        self.answers
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    fn release(&self) {
        self.released.store(true, Ordering::SeqCst);
    }

    fn released(&self) -> bool {
        self.released.load(Ordering::SeqCst)
    }

    fn finish(&self) {
        self.finished.store(true, Ordering::SeqCst);
    }

    fn finished(&self) -> bool {
        self.finished.load(Ordering::SeqCst)
    }
}

/// The harnesses the fake body reports to, keyed by the call's token, so two
/// tests in one process never read each other's run.
static HARNESSES: Mutex<Vec<(String, Arc<Harness>)>> = Mutex::new(Vec::new());

/// The one fake blocking handler: it reports its start, polls its probe until
/// the probe says stop, records that answer and the one after it, and ends when
/// the test releases it or when its own deadline passes.
struct FakeBlockingTool;

impl BlockingTool for FakeBlockingTool {
    const NAME: &'static str = "fake_blocking";

    fn run(
        args: &JsonValue,
        _cwd: &Path,
        stop: &CancelProbe,
    ) -> core::result::Result<ToolOutput, ErrorRecord> {
        let harness = harness_for(args)?;
        harness.started.notify_one();
        let deadline = Instant::now() + BODY_DEADLINE;
        let mut recorded = false;
        loop {
            if stop.stop() && !recorded {
                let stopped_at = Instant::now();
                let next = stop.stop();
                harness.record(stopped_at, [true, next]);
                recorded = true;
                harness.recorded.notify_one();
            }
            if harness.released() || Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(POLL_GAP);
        }
        harness.finish();
        if recorded {
            return Err(ErrorRecord::new(
                ToolErrorKind::Cancelled,
                format!("{} cancelled by user", Self::NAME),
            ));
        }
        Ok(ToolOutput::text(format!(
            "{} reached its deadline",
            Self::NAME
        )))
    }
}

/// The one fake grammar handler: it reports its start and polls its probe until
/// the test releases it or its own deadline passes.
struct FakeGrammarTool;

impl GrammarTool for FakeGrammarTool {
    const NAME: &'static str = "fake_grammar";

    fn run(
        args: &JsonValue,
        _cwd: &Path,
        stop: &CancelProbe,
        _stores: &GrammarStores,
    ) -> core::result::Result<ToolOutput, ErrorRecord> {
        let harness = harness_for(args)?;
        harness.started.notify_one();
        let deadline = Instant::now() + BODY_DEADLINE;
        let mut stopped = false;
        while !harness.released() && Instant::now() < deadline {
            if stop.stop() {
                stopped = true;
            }
            std::thread::sleep(POLL_GAP);
        }
        harness.finish();
        if stopped {
            return Err(ErrorRecord::new(
                ToolErrorKind::Cancelled,
                format!("{} cancelled by user", Self::NAME),
            ));
        }
        Ok(ToolOutput::text(format!(
            "{} reached its deadline",
            Self::NAME
        )))
    }
}

/// Register a harness under `token`, so the fake body a call runs finds it.
fn register_harness(token: &str) -> Arc<Harness> {
    let harness = Arc::new(Harness::new());
    HARNESSES
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .push((token.to_string(), Arc::clone(&harness)));
    harness
}

/// Drop the harness `token` registered.
fn unregister_harness(token: &str) {
    HARNESSES
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .retain(|(key, _)| key != token);
}

/// The harness the call's token names.
fn harness_for(args: &JsonValue) -> core::result::Result<Arc<Harness>, ErrorRecord> {
    let token = args
        .get("token")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| {
            ErrorRecord::new(
                ToolErrorKind::InvalidArgs,
                "the fake call carries no harness token",
            )
        })?;
    HARNESSES
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .iter()
        .find(|(key, _)| key == token)
        .map(|(_, harness)| Arc::clone(harness))
        .ok_or_else(|| {
            ErrorRecord::new(
                ToolErrorKind::InvalidArgs,
                format!("no harness is registered under `{token}`"),
            )
        })
}

// endregion: --- Test Support
