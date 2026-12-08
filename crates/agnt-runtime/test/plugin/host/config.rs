//! The `personas` key: the persona slugs the session can spawn, read from the
//! persona directory the runtime resolved.
//!
//! The scan is a directory read, so what is asserted here is what a real persona
//! directory answers: every `.md` file's stem, and never `AGENTS.md` — the agent
//! chain file the same directory holds.

use std::path::Path;

use nu_protocol::{Signals, Value};

use crate::config::PluginConfig;
use crate::plugin::{DisplayContext, EmbeddedEngine, HostServices};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

/// WHEN `agent-config` runs, THE `personas` key SHALL answer the stem of every
/// `.md` file in the persona directory, sorted, and SHALL NOT answer `AGENTS.md`
/// — the agent chain file is not a persona.
#[tokio::test]
async fn test_plugin_host_agent_config_personas_lists_the_persona_dir() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let agents_dir = temp.path().join("agents");
    std::fs::create_dir_all(&agents_dir)?;
    for name in ["researcher.md", "developer.md", "AGENTS.md", "notes.txt"] {
        std::fs::write(agents_dir.join(name), "---\nname: persona\n---\n")?;
    }
    let engine = engine_over(temp.path(), &agents_dir)?;

    // -- Exec
    let whole = engine.eval_script("agent-config").await?;
    let field = engine.eval_script("agent-config personas").await?;

    // -- Check
    assert_eq!(
        personas(&whole)?,
        vec!["developer".to_string(), "researcher".to_string()],
        "the whole read must answer every persona file's stem, and never the chain file"
    );
    assert_eq!(
        personas(&field)?,
        vec!["developer".to_string(), "researcher".to_string()],
        "a field read must answer that setting alone"
    );
    Ok(())
}

/// WHEN the persona directory holds no `.md` file, THEN THE `personas` key SHALL
/// answer an empty list instead of an error: a session with no persona on disk
/// reads as none, it never fails the read.
#[tokio::test]
async fn test_plugin_host_agent_config_personas_answers_empty_without_a_dir() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = engine_over(temp.path(), &temp.path().join("absent"))?;

    // -- Exec
    let whole = engine.eval_script("agent-config").await?;

    // -- Check
    assert_eq!(
        personas(&whole)?,
        Vec::<String>::new(),
        "a persona directory that does not exist must read as no persona"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// An engine over `cwd` whose host bridges scan `agents_dir`.
fn engine_over(cwd: &Path, agents_dir: &Path) -> Result<EmbeddedEngine> {
    Ok(EmbeddedEngine::new(
        cwd,
        Signals::empty(),
        HostServices::new(
            PluginConfig::default(),
            DisplayContext::default(),
            agents_dir,
        ),
    )?)
}

/// The `personas` list an `agent-config` answer carries.
fn personas(answer: &Value) -> Result<Vec<String>> {
    let list = answer
        .as_record()?
        .get("personas")
        .ok_or("the read must carry a personas key")?
        .as_list()?;
    let mut slugs = Vec::new();
    for slug in list {
        slugs.push(slug.as_str()?.to_string());
    }
    Ok(slugs)
}

// endregion: --- Test Support
