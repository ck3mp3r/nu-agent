//! What a plugin script's load must refuse: a handler body the compiler rejects
//! fails the load with the compiler's own message.

use crate::plugin::HostServices;
use crate::plugin::engine::EngineError;

use super::EmbeddedEngine;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

/// A handler `def` whose body the IR compiler rejects must fail its plugin's
/// load with the compiler's own message.
///
/// The parser compiles a `def` body while it parses it and records a failure
/// instead of reporting it, so a load that reads only the parse errors registers
/// the handler with no compiled block: the plugin loads "successfully" and the
/// first handler eval answers the opaque "Can't evaluate block in IR mode",
/// which hides the construct the compiler rejected.
#[test]
fn test_plugin_engine_load_reports_a_handlers_compile_error() -> Result<()> {
    // -- Setup & Fixtures: a bare `break` outside a loop is a construct the IR
    // compiler rejects, so the handler's body never compiles.
    let temp = tempfile::tempdir()?;
    let script = temp.path().join("mod.nu");
    std::fs::write(
        &script,
        "def plugin_manifest [] {\n    { name: 'broken', version: '0.1.0', capabilities: [], tools: [] }\n}\n\ndef on_agent_started [context] {\n    break\n}\n",
    )?;
    let engine = EmbeddedEngine::new(temp.path(), HostServices::default())?;

    // -- Exec
    let loaded = engine.declarations(&script);

    // -- Check
    let Err(EngineError::Compile(error)) = loaded else {
        return Err(format!(
            "a handler the compiler rejects must fail the load with the compiler's message, not defer to the eval: {loaded:?}"
        )
        .into());
    };
    assert_eq!(
        error.to_string(),
        "'break' can only be used inside a loop",
        "the load error must be the compiler's own message"
    );
    Ok(())
}

// endregion: --- Tests
