//! The loader's failure seam: a plugin tool call that fails enters the kernel
//! channel as the engine error's own record, not as a flat sentence.
//!
//! The unit tests state each `EngineError` variant, and both faces of the one
//! variant that splits (`Eval`), and assert two things: the record it produces
//! (the classification the channel carries) and the rig error the seam answers
//! (the frozen kernel→rig table's routing). The real-engine tests drive the
//! `DynamicTool` closure over a real engine, so the mapping is asserted where the
//! model's call reaches it.

use std::time::Duration;

use agnt_kernel::plugin::PluginTool;
use agnt_kernel::{ErrorRecord, ToolErrorKind};
use nu_protocol::LabeledError;
use nu_protocol::shell_error::generic::GenericError;
use nu_protocol::{CompileError, ShellError, Signals};
use serde_json::json;

use crate::plugin::HostServices;
use crate::plugin::engine::{EmbeddedEngine, EngineError, EvalClass};
use crate::session::blocking::PoolError;
use crate::types::{RigToolErrorKind, ToolName};

use super::plugin::{dynamic_tool, execution_error};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

/// WHEN an `EngineError` states its record, THE `From<&EngineError>` impl SHALL
/// classify it by the case and carry that case's own sentence — a failure the
/// script raised itself unwrapped — with no structured payload beside it.
#[test]
fn test_plugin_loader_error_record_classifies_every_engine_error() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases();

    // -- Exec & Check
    for case in &cases {
        let record = ErrorRecord::from(&case.error);
        assert_eq!(
            record.kind, case.record_kind,
            "{} must classify as {:?}",
            case.error, case.record_kind
        );
        assert_eq!(
            record.message, case.message,
            "the record must carry the case's own sentence, not a re-wrap"
        );
        assert!(
            record.details.is_none(),
            "the engine states no structured payload: {:?}",
            record.details
        );
    }
    Ok(())
}

/// WHEN a plugin tool call fails, THE closure's mapping SHALL route the record
/// through the frozen kernel→rig table: a plugin `NotFound` and a tool's own
/// reported failure still ride rig `Other`, and only the kinds the table names
/// reach a rig kind of their own.
#[test]
fn test_plugin_loader_execution_error_keeps_the_frozen_routing() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases();

    // -- Exec & Check
    for case in &cases {
        let mapped = execution_error(&case.error);
        assert_eq!(
            mapped.kind(),
            case.rig_kind,
            "{} must ride rig {:?}",
            case.error,
            case.rig_kind
        );
        assert_eq!(
            mapped.message(),
            case.message,
            "rig must carry the case's own sentence, not an other(...) re-wrap"
        );
    }
    Ok(())
}

/// WHEN a declared tool's command does not exist in the script, THE closure SHALL
/// fail with the engine's own sentence, classified by the record and routed by the
/// frozen table to rig `Other`.
#[tokio::test]
async fn test_plugin_loader_declared_tool_with_no_command_fails_through_the_record() -> Result<()> {
    // -- Setup & Fixtures: the script defines a command, so the session state is a
    // real one and the declared tool's own command is the only thing missing.
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;
    engine
        .eval_script("def greet-friend [] { 'hello' }")
        .await?;
    let tool = PluginTool {
        name: "greet".to_string(),
        description: "Greet someone by name.".to_string(),
        parameters: json!({ "type": "object" }),
        preview: None,
        redraw: false,
    };
    let dynamic = dynamic_tool(ToolName::new("greet")?, &tool, &engine);

    // -- Exec
    let answer = dynamic.run(json!({ "name": "Ada" })).await;

    // -- Check
    let error = answer
        .err()
        .ok_or("a declared tool whose command the script lacks must fail its call")?;
    assert_eq!(
        error.kind(),
        RigToolErrorKind::Other,
        "the frozen table routes a plugin NotFound to rig Other"
    );
    assert_eq!(
        error.message(),
        "the plugin defines no command `greet`",
        "the failure must carry the engine's own sentence"
    );
    Ok(())
}

/// WHEN a declared tool's script raises its own failure with `error make`, THE
/// `DynamicTool::run` failure SHALL be that tool's reported failure: the record
/// the seam states classifies it `ToolResultError` with the script's sentence
/// alone, and the frozen table routes it to rig `Other` with that same sentence.
#[tokio::test]
async fn test_plugin_loader_script_raised_failure_keeps_its_own_sentence() -> Result<()> {
    // -- Setup & Fixtures
    let sentence = "cannot render: stateDiagram-v2";
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;
    engine
        .eval_script(&format!(
            "def render [] {{ error make {{ msg: '{sentence}' }} }}"
        ))
        .await?;
    let tool = PluginTool {
        name: "render".to_string(),
        description: "Render a diagram.".to_string(),
        parameters: json!({ "type": "object" }),
        preview: None,
        redraw: false,
    };

    // -- Exec: the seam's own call first, then the closure the model reaches.
    let answered = engine.eval_tool("render", json!({}), EvalClass::Tool).await;
    let dynamic = dynamic_tool(ToolName::new("render")?, &tool, &engine);
    let answer = dynamic.run(json!({})).await;

    // -- Check
    let engine_error = answered
        .err()
        .ok_or("a script that raises must fail its call")?;
    let record = ErrorRecord::from(&engine_error);
    assert_eq!(
        record.kind,
        ToolErrorKind::ToolResultError,
        "a failure the script reported itself is the tool's own: {engine_error}"
    );
    assert_eq!(
        record.message, sentence,
        "the record must carry the script's own sentence, never the host's wrapper"
    );
    let error = answer
        .err()
        .ok_or("a script that raises must fail its call")?;
    assert_eq!(
        error.kind(),
        RigToolErrorKind::Other,
        "the frozen table routes a tool's reported failure to rig Other"
    );
    assert_eq!(
        error.message(),
        sentence,
        "rig must carry the script's own sentence"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// One engine failure, the classification its record must state, the sentence that
/// record must carry, and the rig kind the frozen table routes that classification
/// to.
struct Case {
    error: EngineError,
    record_kind: ToolErrorKind,
    message: &'static str,
    rig_kind: RigToolErrorKind,
}

/// Every `EngineError` case, with its record classification, the sentence its
/// record must carry, and its routed rig kind.
///
/// The `Eval` rows are the one split: a failure the script raised itself — a
/// labeled error under no code, or under the code `error make` documents — carries
/// its own sentence unwrapped, and every engine-raised failure keeps the wrapper
/// the host writes.
fn cases() -> Vec<Case> {
    use ToolErrorKind as Record;

    vec![
        Case {
            error: EngineError::Read {
                path: "/plugins/greeter/mod.nu".to_string(),
                message: "No such file".to_string(),
            },
            record_kind: Record::Other,
            message: "the plugin script `/plugins/greeter/mod.nu` could not be read: No such file",
            rig_kind: RigToolErrorKind::Other,
        },
        Case {
            error: EngineError::Surface(Box::new(generic_error("the surface was refused"))),
            record_kind: Record::Other,
            message: "the plugin surface cannot be committed to the session: the surface was refused",
            rig_kind: RigToolErrorKind::Other,
        },
        Case {
            error: EngineError::Eval(Box::new(generic_error("the eval did not parse"))),
            record_kind: Record::Other,
            message: "the plugin did not evaluate: the eval did not parse",
            rig_kind: RigToolErrorKind::Other,
        },
        Case {
            error: EngineError::Eval(Box::new(labeled_error(
                "cannot render: stateDiagram-v2",
                None,
            ))),
            record_kind: Record::ToolResultError,
            message: "cannot render: stateDiagram-v2",
            rig_kind: RigToolErrorKind::Other,
        },
        Case {
            error: EngineError::Eval(Box::new(labeled_error(
                "cannot render: sequenceDiagram",
                Some("nu::shell::error"),
            ))),
            record_kind: Record::ToolResultError,
            message: "cannot render: sequenceDiagram",
            rig_kind: RigToolErrorKind::Other,
        },
        Case {
            error: EngineError::Eval(Box::new(labeled_error(
                "cannot convert `a` to int",
                Some("nu::shell::type_mismatch"),
            ))),
            record_kind: Record::Other,
            message: "the plugin did not evaluate: cannot convert `a` to int",
            rig_kind: RigToolErrorKind::Other,
        },
        Case {
            error: EngineError::Compile(CompileError::NotInALoop {
                msg: "'break' can only be used inside a loop".to_string(),
                span: None,
            }),
            record_kind: Record::Other,
            message: "the plugin did not compile: 'break' can only be used inside a loop",
            rig_kind: RigToolErrorKind::Other,
        },
        Case {
            error: EngineError::MissingCommand("greet".to_string()),
            record_kind: Record::NotFound,
            message: "the plugin defines no command `greet`",
            rig_kind: RigToolErrorKind::Other,
        },
        Case {
            error: EngineError::Arguments {
                command: "greet".to_string(),
                message: "the argument `name` is required".to_string(),
            },
            record_kind: Record::InvalidArgs,
            message: "the declared tool `greet` cannot take these arguments: the argument `name` is required",
            rig_kind: RigToolErrorKind::InvalidArgs,
        },
        Case {
            error: EngineError::Pool(PoolError::Cancelled),
            record_kind: Record::Provider,
            message: "the plugin's eval never ran: the blocking pool task was cancelled",
            rig_kind: RigToolErrorKind::Other,
        },
        Case {
            error: EngineError::Deadline(Duration::from_secs(30)),
            record_kind: Record::Timeout,
            message: "the plugin handler did not answer within 30s",
            rig_kind: RigToolErrorKind::Timeout,
        },
    ]
}

/// A plain shell error whose own sentence is `message`.
fn generic_error(message: &'static str) -> ShellError {
    ShellError::Generic(GenericError::new_internal(message, message))
}

/// The failure `error make` raises: a labeled error under `code`, when the record
/// names one.
fn labeled_error(message: &'static str, code: Option<&'static str>) -> ShellError {
    let labeled = LabeledError::new(message);
    let labeled = match code {
        Some(code) => labeled.with_code(code),
        None => labeled,
    };
    ShellError::LabeledError(Box::new(labeled))
}

// endregion: --- Test Support
