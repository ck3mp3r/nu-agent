//! `discover_plugins`: the plugin directories one plugin directory holds.
//!
//! Discovery reads the file system and nothing else, so these tests run in the
//! fast unit suite: no plugin engine, no manifest, no network.

use crate::plugin::discovery::{MOD_SCRIPT, discover_plugins};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// Write an empty script at `plugin`'s `relative` path, creating the subtree.
fn write_script(plugin: &std::path::Path, relative: &str) -> Result<()> {
    let script = plugin.join(relative);
    if let Some(parent) = script.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(script, "\n")?;
    Ok(())
}

/// WHEN the plugin directory holds subdirectories with and without a plugin script,
/// THEN `discover_plugins` SHALL name only the ones that hold one, sorted by name.
#[test]
fn test_plugin_discovery_names_the_directories_holding_a_script() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    for plugin in ["greeter", "journal", "unfinished"] {
        std::fs::create_dir_all(root.join(plugin))?;
    }
    write_script(&root.join("greeter"), MOD_SCRIPT)?;
    write_script(&root.join("journal"), MOD_SCRIPT)?;
    std::fs::write(root.join("unfinished/handlers.nu"), "\n")?;
    // A plugin script at the plugin directory's own root declares no plugin: it is
    // the plugin directory, not a plugin inside it.
    write_script(root, MOD_SCRIPT)?;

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

/// WHEN the plugin tree is deeper than one level, THEN `discover_plugins` SHALL
/// find every plugin at any depth, one result path per plugin, recorded as the
/// plugin directory itself.
#[test]
fn test_plugin_discovery_walks_the_tree_at_any_depth() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let deep = root.join("a/b/deep");
    let shallow = root.join("shallow");
    write_script(&deep, MOD_SCRIPT)?;
    write_script(&shallow, MOD_SCRIPT)?;
    std::fs::create_dir_all(root.join("a/empty/b/c"))?;

    // -- Exec
    let found = discover_plugins(root);

    // -- Check
    assert_eq!(
        found,
        [deep, shallow],
        "a plugin three directories down is found as its own directory"
    );
    Ok(())
}

/// WHEN a plugin directory holds its own nested entry holders, THEN
/// `discover_plugins` SHALL NOT descend into it: the plugin's own `test/` suite
/// and its directory packages are never a second plugin.
#[test]
fn test_plugin_discovery_does_not_descend_into_a_plugin() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let plugin = root.join("mermaid");
    write_script(&plugin, MOD_SCRIPT)?;
    // Every entry name the walk would otherwise classify, one level down.
    write_script(&plugin.join("sequence"), MOD_SCRIPT)?;
    write_script(&plugin.join("block"), "mod.nu")?;
    write_script(&plugin.join("test"), MOD_SCRIPT)?;
    write_script(&plugin.join("test"), "mod.nu")?;

    // -- Exec
    let found = discover_plugins(root);

    // -- Check
    assert_eq!(
        found,
        [plugin],
        "a nested entry holder belongs to the plugin that holds it"
    );
    Ok(())
}

/// WHEN the walk runs twice over the same tree, THEN the result order SHALL be
/// the same and equal the lexicographic order of the paths.
#[test]
fn test_plugin_discovery_sorts_the_collected_paths() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    for path in [
        "b-plugin",
        "a-plugin",
        "a-group/z-plugin",
        "a-group/a-plugin",
    ] {
        write_script(&root.join(path), MOD_SCRIPT)?;
    }

    // -- Exec
    let first = discover_plugins(root);
    let second = discover_plugins(root);

    // -- Check
    assert_eq!(first, second, "two walks of one tree must answer alike");
    assert_eq!(
        first,
        [
            root.join("a-group/a-plugin"),
            root.join("a-group/z-plugin"),
            root.join("a-plugin"),
            root.join("b-plugin"),
        ],
        "the collected paths answer in lexicographic order"
    );
    Ok(())
}

/// WHEN a directory entry is a symlink to a plugin directory, THEN the walk SHALL
/// not descend through it: a symlinked tree is nobody's plugin.
#[cfg(unix)]
#[test]
fn test_plugin_discovery_does_not_walk_a_symlinked_directory() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let root = temp.path().join("plugins");
    let real = temp.path().join("elsewhere/greeter");
    write_script(&real, MOD_SCRIPT)?;
    std::fs::create_dir_all(&root)?;
    std::os::unix::fs::symlink(&real, root.join("greeter"))?;
    write_script(&root.join("journal"), MOD_SCRIPT)?;

    // -- Exec
    let found = discover_plugins(&root);

    // -- Check
    assert_eq!(
        found,
        [root.join("journal")],
        "a symlinked plugin directory is neither a plugin nor walked through"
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
