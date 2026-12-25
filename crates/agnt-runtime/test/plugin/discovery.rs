//! `discover_plugins`: the plugin directories one plugin directory holds.
//!
//! Discovery reads the file system and nothing else, so these tests run in the
//! fast unit suite: no plugin engine, no manifest, no network.

use crate::plugin::discovery::{MOD_SCRIPT, discover_plugins};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN a plugin directory holds subdirectories with and without a plugin script,
/// THEN `discover_plugins` SHALL name only the ones that hold one, sorted by
/// name.
#[test]
fn test_plugin_discovery_names_the_directories_holding_a_script() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    for plugin in ["greeter", "journal", "unfinished"] {
        std::fs::create_dir_all(root.join(plugin))?;
    }
    std::fs::write(root.join("greeter").join(MOD_SCRIPT), "\n")?;
    std::fs::write(root.join("journal").join(MOD_SCRIPT), "\n")?;
    std::fs::write(root.join("unfinished/handlers.nu"), "\n")?;
    // A plugin script at the plugin directory's own root declares no plugin: it is
    // the plugin directory, not a plugin inside it.
    std::fs::write(root.join(MOD_SCRIPT), "\n")?;

    // -- Exec
    let found = discover_plugins(root);

    // -- Check
    assert_eq!(
        found,
        [root.join("greeter"), root.join("journal")],
        "only the directories holding a plugin script are plugins, sorted by name"
    );
    Ok(())
}

/// WHEN a plugin directory holds a nested subdirectory with a plugin script, THEN
/// `discover_plugins` SHALL NOT descend into it: discovery is one level deep.
#[test]
fn test_plugin_discovery_does_not_descend_into_a_plugin() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    std::fs::create_dir_all(root.join("greeter/nested"))?;
    std::fs::write(root.join("greeter").join(MOD_SCRIPT), "\n")?;
    std::fs::write(root.join("greeter/nested").join(MOD_SCRIPT), "\n")?;

    // -- Exec
    let found = discover_plugins(root);

    // -- Check
    assert_eq!(
        found,
        [root.join("greeter")],
        "a nested plugin script belongs to the plugin that holds it"
    );
    Ok(())
}

/// WHEN the plugin directory does not exist, THEN `discover_plugins` SHALL answer
/// no plugin rather than fail: a session with no plugin directory runs no plugin.
#[test]
fn test_plugin_discovery_absent_directory_answers_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let absent = temp.path().join("plugins");

    // -- Exec
    let found = discover_plugins(&absent);

    // -- Check
    assert!(
        found.is_empty(),
        "an absent plugin directory must hold no plugin; got {found:?}"
    );
    Ok(())
}

/// WHEN the plugin directory holds no subdirectory, THEN `discover_plugins` SHALL
/// answer no plugin: an empty directory is a session with no plugin.
#[test]
fn test_plugin_discovery_empty_directory_answers_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;

    // -- Exec
    let found = discover_plugins(temp.path());

    // -- Check
    assert!(
        found.is_empty(),
        "an empty plugin directory must hold no plugin; got {found:?}"
    );
    Ok(())
}
