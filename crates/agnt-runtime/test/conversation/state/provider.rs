//! The shared model slot's three states: built, pending, building.
//!
//! Two consumers read one slot — the turn executor and the compactor — so a
//! reader that cannot be served must yield instead of waiting: a wedged build
//! then holds only the consumer that started it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use rig::test_utils::MockCompletionModel;

use super::*;
use crate::config::{ModelConfig, ProviderConfig, resolve_preamble};
use crate::conversation::managers::ProviderManager;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// A slot holding a built mock model.
fn slot() -> ModelSlot {
    ModelSlot::from_model(MockCompletionModel::default().erase())
}

/// A startup plugin config whose provider block carries `preamble`, listing
/// `model` under it.
fn plugin_config_with_preamble(provider: &str, model: &str, preamble: &str) -> PluginConfig {
    let provider_config = ProviderConfig {
        preamble: Some(preamble.to_string()),
        models: HashMap::from([(model.to_string(), ModelConfig::default())]),
        ..ProviderConfig::default()
    };
    PluginConfig {
        providers: HashMap::from([(provider.to_string(), provider_config)]),
        ..PluginConfig::default()
    }
}

// ---------------------------------------------------------------------------
// Built
// ---------------------------------------------------------------------------

/// WHEN a switch left nothing pending, THE ModelSlot SHALL serve the model it
/// holds from `try_built`.
#[tokio::test]
async fn try_built_serves_a_fresh_slot() -> Result<()> {
    // -- Setup & Fixtures
    let slot = slot();

    // -- Exec
    let served = slot.try_built();

    // -- Check
    assert!(served.is_some(), "a fresh slot answers its reader");
    assert!(!slot.is_pending(), "nothing marked the slot stale");
    assert!(!slot.is_building(), "nobody took a build");
    Ok(())
}

// ---------------------------------------------------------------------------
// Pending
// ---------------------------------------------------------------------------

/// WHEN a switch marked the slot stale, THE ModelSlot SHALL answer `None` from
/// `try_built`, so the reader yields rather than waits.
#[tokio::test]
async fn try_built_yields_on_a_pending_slot() -> Result<()> {
    // -- Setup & Fixtures
    let slot = slot();

    // -- Exec
    slot.mark_pending();

    // -- Check
    assert!(
        slot.try_built().is_none(),
        "a stale slot asks its reader to yield"
    );
    assert!(slot.is_pending(), "the staleness stays until a build lands");
    Ok(())
}

// ---------------------------------------------------------------------------
// Building
// ---------------------------------------------------------------------------

/// WHEN a consumer owns the build, THE ModelSlot SHALL answer `None` from
/// `try_built`, so a second consumer never waits on another's build.
#[tokio::test]
async fn try_built_yields_on_a_building_slot() -> Result<()> {
    // -- Setup & Fixtures
    let slot = slot();

    // -- Exec
    slot.mark_building();

    // -- Check
    assert!(
        slot.try_built().is_none(),
        "a build in flight is not a reader's to wait on"
    );
    assert!(slot.is_building(), "the ownership stands until an install");
    assert!(!slot.is_pending(), "ownership is not a config staleness");
    Ok(())
}

/// WHEN an install lands, THE ModelSlot SHALL release the build ownership and
/// serve the installed model.
#[tokio::test]
async fn install_releases_the_build_ownership() -> Result<()> {
    // -- Setup & Fixtures
    let slot = slot();
    slot.mark_pending();
    slot.mark_building();

    // -- Exec
    slot.install(MockCompletionModel::default().erase());

    // -- Check
    assert!(!slot.is_building(), "the install ends the ownership");
    assert!(!slot.is_pending(), "the install answers the staleness");
    assert!(
        slot.try_built().is_some(),
        "the slot is built and fresh after the install"
    );
    Ok(())
}

/// WHILE a build is running, THE ModelSlot SHALL own it; WHEN the build fails,
/// THE ModelSlot SHALL release the ownership and stay stale, so the next use
/// tries again.
#[tokio::test]
async fn ensure_owns_the_build_and_releases_it_on_failure() -> Result<()> {
    // -- Setup & Fixtures
    let slot = slot();
    slot.mark_pending();
    let reader = slot.clone();

    // -- Exec: a build that fails while a second consumer reads the slot.
    let failing = slot
        .ensure(|| {
            let reader = reader.clone();
            async move {
                assert!(
                    reader.try_built().is_none(),
                    "a reader mid-build yields instead of waiting"
                );
                Err(crate::error::RuntimeError::Custom(
                    "provider unreachable".to_string(),
                ))
            }
        })
        .await;

    // -- Check
    assert!(failing.is_err(), "the build's failure reaches the caller");
    assert!(!slot.is_building(), "a failed build releases the ownership");
    assert!(slot.is_pending(), "a failed build leaves the slot stale");
    Ok(())
}

/// WHEN a build lands, THE ModelSlot SHALL install it and clear both the
/// staleness and the ownership.
#[tokio::test]
async fn ensure_installs_the_built_model() -> Result<()> {
    // -- Setup & Fixtures
    let slot = slot();
    slot.mark_pending();

    // -- Exec
    slot.ensure(|| async { Ok(MockCompletionModel::default().erase()) })
        .await?;

    // -- Check
    assert!(!slot.is_building(), "the install ends the ownership");
    assert!(!slot.is_pending(), "the install answers the staleness");
    assert!(
        slot.try_built().is_some(),
        "the slot serves the built model"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Pending from start
// ---------------------------------------------------------------------------

/// A slot that starts pending, holding no model.
fn pending_slot() -> ModelSlot {
    ModelSlot::pending()
}

/// A slot that starts pending SHALL hold no model and answer `None` from
/// `try_built`, so a reader yields before the first build instead of waiting on
/// one.
#[tokio::test]
async fn pending_slot_holds_no_model_before_the_first_build() -> Result<()> {
    // -- Setup & Fixtures
    let slot = pending_slot();

    // -- Exec
    let served = slot.try_built();

    // -- Check
    assert!(
        served.is_none(),
        "a never-built slot asks its reader to yield"
    );
    assert!(slot.is_pending(), "a pending slot starts stale");
    assert!(!slot.is_building(), "no consumer owns a build yet");
    assert!(
        slot.model().is_none(),
        "nothing has built a model into the slot"
    );
    assert!(
        slot.cell()
            .lock()
            .map_err(|_| "the model cell should not be poisoned")?
            .is_none(),
        "the shared cell a consumer holds is empty"
    );
    Ok(())
}

/// WHEN the pending slot installs a built model, THEN every reader SHALL be
/// served it, and the model SHALL report the identity the build landed on.
#[tokio::test]
async fn pending_slot_serves_the_installed_model_to_every_reader() -> Result<()> {
    // -- Setup & Fixtures
    let slot = pending_slot();
    let built = MockCompletionModel::default().erase();

    // -- Exec
    slot.install(built);
    let served = slot.try_built();
    let held = slot.model();

    // -- Check
    assert_eq!(
        served.as_ref().map(|model| model.name()),
        Some("mock"),
        "a reader is served the model the install landed"
    );
    assert_eq!(
        held.as_ref().map(|model| model.name()),
        Some("mock"),
        "the cell holds the installed model"
    );
    Ok(())
}

/// WHEN a pending slot's first use builds, THE ModelSlot SHALL call the build
/// seam exactly once and then serve the model it installed.
#[tokio::test]
async fn pending_slot_builds_once_at_its_first_use() -> Result<()> {
    // -- Setup & Fixtures
    let slot = pending_slot();
    let builds = AtomicUsize::new(0);
    let build = || {
        builds.fetch_add(1, Ordering::SeqCst);
        async { Ok(MockCompletionModel::default().erase()) }
    };

    // -- Exec
    assert_eq!(
        builds.load(Ordering::SeqCst),
        0,
        "constructing a pending slot calls no build"
    );
    slot.ensure(build).await?;
    slot.ensure(build).await?;

    // -- Check
    assert_eq!(
        builds.load(Ordering::SeqCst),
        1,
        "the first use pays the build and every later use is served"
    );
    assert!(!slot.is_pending(), "the install answers the staleness");
    assert!(slot.try_built().is_some(), "the built model is served");
    Ok(())
}

/// IF a pending slot's build fails, THEN the error SHALL reach the caller and
/// the slot SHALL stay pending, so the next use tries again.
#[tokio::test]
async fn pending_slot_failed_build_stays_pending_for_the_next_use() -> Result<()> {
    // -- Setup & Fixtures
    let slot = pending_slot();
    let builds = AtomicUsize::new(0);
    let failing = || {
        builds.fetch_add(1, Ordering::SeqCst);
        async {
            Err(crate::error::RuntimeError::Custom(
                "provider unreachable".to_string(),
            ))
        }
    };

    // -- Exec
    let first = slot.ensure(failing).await;
    let second = slot.ensure(failing).await;

    // -- Check
    assert!(
        first.is_err(),
        "the first build's failure reaches its caller"
    );
    assert!(
        second.is_err(),
        "the next use tries the build again and reports it"
    );
    assert_eq!(
        builds.load(Ordering::SeqCst),
        2,
        "a failed build is not remembered as done"
    );
    assert!(slot.is_pending(), "a failed build leaves the slot stale");
    Ok(())
}

// ---------------------------------------------------------------------------
// Preamble across a model switch
// ---------------------------------------------------------------------------

/// WHEN switch_model resolves a new model, THE config preamble SHALL be the
/// canonical resolution for the new provider/model, never the silent `None` a
/// whole-config replacement leaves behind.
#[test]
fn test_conversation_state_provider_switch_model_reresolves_preamble() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = plugin_config_with_preamble("openai", "gpt-5.4", "You speak plainly.");
    let expected = resolve_preamble(&plugin_config, "openai", "gpt-5.4")
        .ok_or("the provider preamble should resolve")?;
    let mut state = ProviderState::new(Config::default(), Some(plugin_config));

    // -- Exec
    state.switch_model("openai/gpt-5.4")?;

    // -- Check
    assert_eq!(
        ProviderManager::provider_config(&state).preamble.as_deref(),
        Some(expected.as_str()),
        "the switch re-derives the preamble for the new provider/model"
    );
    Ok(())
}

/// WHEN the resolved provider/model carries the same preamble as the outgoing
/// config, THEN a model switch SHALL leave the config preamble byte-identical.
#[test]
fn test_conversation_state_provider_switch_model_keeps_the_preamble_bytes() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = plugin_config_with_preamble("openai", "gpt-4o", "You speak plainly.");
    let outgoing = resolve_preamble(&plugin_config, "openai", "gpt-4o")
        .ok_or("the provider preamble should resolve")?;
    let config = Config {
        provider: "openai".to_string(),
        model: "gpt-4o".to_string(),
        preamble: Some(outgoing.clone()),
        ..Config::default()
    };
    let mut state = ProviderState::new(config, Some(plugin_config));

    // -- Exec
    state.switch_model("openai/gpt-5.4")?;

    // -- Check
    assert_eq!(
        ProviderManager::provider_config(&state).preamble.as_deref(),
        Some(outgoing.as_str()),
        "a same-provider switch holds the preamble bytes"
    );
    Ok(())
}

/// WHEN a switch lands on a provider with its own preamble, THE config
/// preamble SHALL be the new provider's, not the outgoing one.
#[test]
fn test_conversation_state_provider_switch_model_takes_the_new_provider_preamble() -> Result<()> {
    // -- Setup & Fixtures
    let mut plugin_config = plugin_config_with_preamble("openai", "gpt-4o", "OpenAI preamble.");
    plugin_config.providers.insert(
        "anthropic".to_string(),
        ProviderConfig {
            preamble: Some("Anthropic preamble.".to_string()),
            models: HashMap::from([("claude-sonnet-4".to_string(), ModelConfig::default())]),
            ..ProviderConfig::default()
        },
    );
    let outgoing = resolve_preamble(&plugin_config, "openai", "gpt-4o")
        .ok_or("the outgoing provider preamble should resolve")?;
    let config = Config {
        provider: "openai".to_string(),
        model: "gpt-4o".to_string(),
        preamble: Some(outgoing),
        ..Config::default()
    };
    let mut state = ProviderState::new(config, Some(plugin_config));

    // -- Exec
    state.switch_model("anthropic/claude-sonnet-4")?;

    // -- Check
    assert_eq!(
        ProviderManager::provider_config(&state).preamble.as_deref(),
        Some("Anthropic preamble."),
        "the switch adopts the new provider's preamble"
    );
    Ok(())
}

/// IF resolve_model fails for the new spec, THEN switch_model SHALL return its
/// error and leave the previous config, preamble included, unchanged.
#[test]
fn test_conversation_state_provider_switch_model_failed_resolve_keeps_the_preamble() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = plugin_config_with_preamble("openai", "gpt-4o", "You speak plainly.");
    let outgoing = resolve_preamble(&plugin_config, "openai", "gpt-4o")
        .ok_or("the provider preamble should resolve")?;
    let config = Config {
        provider: "openai".to_string(),
        model: "gpt-4o".to_string(),
        preamble: Some(outgoing.clone()),
        ..Config::default()
    };
    let mut state = ProviderState::new(config, Some(plugin_config));

    // -- Exec
    let failed = state.switch_model("not-a-provider-spec");

    // -- Check
    assert!(failed.is_err(), "a spec without a provider is refused");
    assert_eq!(
        ProviderManager::provider_config(&state).preamble.as_deref(),
        Some(outgoing.as_str()),
        "a failed switch leaves the previous preamble in place"
    );
    Ok(())
}
