//! `AgentRuntimeBuilder::build` tests.
//!
//! `build` registers every tool group on a real rig `ToolServer` and creates the
//! audit log directory under the XDG data home. These tests drive the real
//! entry point and inspect the registered tool set.

use super::*;

use crate::bus::Bus;
use crate::config::Config;
use crate::conversation::builder::AgentRuntimeBuilder;
use crate::tools::closure::{ClosureMetadata, ClosureParameter, ClosureRegistry, NoopEvaluator};
use crate::tools::handler::tree_sitter::GrammarStores;
use std::time::Duration;

// region:    --- Test Support

/// Points `XDG_DATA_HOME` at a tempdir for the lifetime of the value.
///
/// `AgentRuntimeBuilder::build` creates the audit log directory under the XDG
/// data home, so the test must not write into the developer's real home.
struct DataHomeGuard {
    previous: Option<std::ffi::OsString>,
}

impl DataHomeGuard {
    fn apply(dir: &std::path::Path) -> Self {
        let previous = std::env::var_os("XDG_DATA_HOME");
        // SAFETY: every test that applies this guard is `#[serial]`, so no
        // other test reads the environment while it is set.
        unsafe { std::env::set_var("XDG_DATA_HOME", dir) };
        Self { previous }
    }
}

impl Drop for DataHomeGuard {
    fn drop(&mut self) {
        match self.previous.take() {
            // SAFETY: see `DataHomeGuard::apply`.
            Some(previous) => unsafe { std::env::set_var("XDG_DATA_HOME", previous) },
            // SAFETY: see `DataHomeGuard::apply`.
            None => unsafe { std::env::remove_var("XDG_DATA_HOME") },
        }
    }
}

/// The metadata of a script tool with one required parameter.
fn closure_metadata() -> ClosureMetadata {
    ClosureMetadata {
        params: vec![ClosureParameter {
            name: "x".to_string(),
            is_required: true,
        }],
    }
}

/// The names registered on `handle`, in registration order.
fn registered_names(handle: &rig::tool::server::ToolServerHandle) -> Vec<String> {
    handle
        .snapshot()
        .definitions()
        .iter()
        .map(|def| def.name.as_str().to_string())
        .collect()
}

/// The names `builtin_tool_definitions` produces, in order.
fn builtin_names() -> Result<Vec<String>> {
    Ok(builtin_tool_definitions()?
        .into_iter()
        .map(|def| def.name.as_str().to_string())
        .collect())
}

/// Build a runtime with `registry` over a tempdir.
async fn build_with(
    registry: &ClosureRegistry,
) -> Result<(rig::tool::server::ToolServerHandle, tempfile::TempDir)> {
    let temp = tempfile::tempdir()?;
    let guard = DataHomeGuard::apply(temp.path());
    let cwd = temp.path().to_path_buf();
    let builder = AgentRuntimeBuilder::new(&Config::default(), cwd.clone(), cwd, Bus::default());
    builder
        .build(
            registry,
            std::sync::Arc::new(NoopEvaluator),
            Duration::from_secs(5),
            temp.path().join("tool_audit.log"),
            std::sync::Arc::new(GrammarStores::default()),
        )
        .await
        .map_err(|e| format!("build must succeed: {e}"))?;
    let handle = builder.tool_server_handle().clone();
    drop(guard);
    Ok((handle, temp))
}

// endregion: --- Test Support

/// `tool_budget` answers a clone of the builder's own handle: a write through it
/// is what the builder's own accessor reads.
#[test]
fn tool_budget_shares_the_builder_handle() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cwd = temp.path().to_path_buf();
    let builder = AgentRuntimeBuilder::new(&Config::default(), cwd.clone(), cwd, Bus::default());

    // -- Exec
    let budget = builder.tool_budget();
    budget.set_text_bytes(4321);

    // -- Check
    assert_eq!(
        builder.max_tool_result_bytes(),
        4321,
        "the handle a root receives must share the builder's atomics"
    );
    Ok(())
}

#[tokio::test]
#[serial_test::serial]
async fn build_with_empty_closure_registry_registers_only_builtins() -> Result<()> {
    // -- Setup & Fixtures
    let registry = ClosureRegistry::default();

    // -- Exec
    let (handle, _temp) = build_with(&registry).await?;

    // -- Check
    assert_eq!(
        registered_names(&handle),
        builtin_names()?,
        "an empty closure registry must register exactly the builtin tools"
    );
    Ok(())
}

#[tokio::test]
#[serial_test::serial]
async fn build_with_one_closure_registers_the_closure_tool() -> Result<()> {
    // -- Setup & Fixtures
    let mut registry = ClosureRegistry::default();
    registry.register("cov_closure".to_string(), closure_metadata());

    // -- Exec
    let (handle, _temp) = build_with(&registry).await?;

    // -- Check
    let names = registered_names(&handle);
    assert!(
        names.contains(&"cov_closure".to_string()),
        "the closure tool must be registered on the tool server, got: {names:?}"
    );
    assert_eq!(
        names.len(),
        builtin_names()?.len() + 1,
        "exactly one closure tool must be added to the builtin set"
    );
    Ok(())
}
