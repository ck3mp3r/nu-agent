use super::*;

use std::path::{Path, PathBuf};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// A per-test cache root: resolution and the write are filesystem work.
fn unique_temp_dir(tag: &str) -> std::io::Result<PathBuf> {
    let dir = std::env::temp_dir().join(format!(
        "agnt-cli-agent-url-file-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// An environment map carrying `overrides` only, so no level of the ladder reads
/// the host's own value.
fn env_with(overrides: &[(&str, &Path)]) -> Result<EnvMap> {
    let mut env = EnvMap::new();
    for (key, value) in overrides {
        let value = value.to_str().ok_or("utf8 path")?;
        env.insert((*key).to_string(), value.to_string());
    }
    Ok(env)
}

/// The agents directory the plugin reads, under `root`.
fn agents_dir(root: &Path) -> PathBuf {
    root.join("nu-agent").join("teams").join("agents")
}

/// The temp file the publish writes before it renames.
fn temp_of(path: &Path) -> PathBuf {
    path.with_extension("url.tmp")
}

#[test]
fn test_dispatch_agent_url_file_publish_lands_under_the_override_root() -> Result<()> {
    // -- Setup & Fixtures
    let root = unique_temp_dir("override")?;
    let env = env_with(&[(ENV_CACHE_HOME, root.as_path())])?;
    let file = AgentUrlFile::resolve("auth-spike-developer", &env)?;
    let expected = agents_dir(&root).join("auth-spike-developer.url");

    // -- Exec
    file.publish("http://127.0.0.1:7788")?;

    // -- Check: the content is the base URL and exactly one trailing newline.
    assert_eq!(
        std::fs::read_to_string(&expected)?,
        "http://127.0.0.1:7788\n"
    );
    assert!(
        !temp_of(&expected).exists(),
        "the temp file is renamed away, never left behind"
    );
    Ok(())
}

/// WHEN the override is unset, THE ladder SHALL resolve the root from the XDG
/// cache leg, so the file lands where the plugin's own ladder points.
#[test]
fn test_dispatch_agent_url_file_publish_follows_the_xdg_leg() -> Result<()> {
    // -- Setup & Fixtures
    let root = unique_temp_dir("xdg")?;
    let env = env_with(&[("XDG_CACHE_HOME", root.as_path())])?;
    let file = AgentUrlFile::resolve("auth-spike-reviewer", &env)?;
    let expected = agents_dir(&root).join("auth-spike-reviewer.url");

    // -- Exec
    file.publish("http://127.0.0.1:7789")?;

    // -- Check
    assert_eq!(
        std::fs::read_to_string(&expected)?,
        "http://127.0.0.1:7789\n"
    );
    Ok(())
}

/// WHEN the same name publishes again, THE publish SHALL replace the previous
/// generation's URL: a reader that re-reads the file never keeps the old one.
#[test]
fn test_dispatch_agent_url_file_publish_replaces_a_previous_generation() -> Result<()> {
    // -- Setup & Fixtures
    let root = unique_temp_dir("replace")?;
    let env = env_with(&[(ENV_CACHE_HOME, root.as_path())])?;
    let file = AgentUrlFile::resolve("auth-spike-researcher", &env)?;
    let expected = agents_dir(&root).join("auth-spike-researcher.url");
    file.publish("http://127.0.0.1:7000")?;

    // -- Exec
    file.publish("http://127.0.0.1:7001")?;

    // -- Check
    assert_eq!(
        std::fs::read_to_string(&expected)?,
        "http://127.0.0.1:7001\n"
    );
    Ok(())
}

/// WHEN a name is not one plain path component, THE resolve SHALL refuse it:
/// a name never steers the write outside the agents directory.
#[test]
fn test_dispatch_agent_url_file_resolve_refuses_a_name_that_escapes_the_directory() -> Result<()> {
    // -- Setup & Fixtures
    let root = unique_temp_dir("refuse")?;
    let env = env_with(&[(ENV_CACHE_HOME, root.as_path())])?;

    // -- Exec & Check
    for name in ["../escape", "a/b", "a\\b", "", ".", ".."] {
        assert!(
            AgentUrlFile::resolve(name, &env).is_err(),
            "{name:?} must not resolve to a published file"
        );
    }
    Ok(())
}
