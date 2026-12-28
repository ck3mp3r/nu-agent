//! The pools a posting refreshes: which pool a refresh replaces, the rows it
//! leaves behind, and the order a refreshed session pool keeps.

use agnt_runtime::protocol::picker::AgentPickerOption;
use agnt_runtime::session::SessionInfo;

use crate::tty_loop::effect::Effect;
use crate::tty_loop::model::LoopModel;
use crate::tty_loop::msg::{LoopMsg, LoopPosting};
use crate::tty_loop::picker::PickerPools;
use crate::tty_loop::selector::SelectorKind;

use super::super::support::{
    agent_catalog, model_catalog, model_over_catalogs, session_catalog, theme_catalog,
};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN `LoopMsg::ModelPool` folds, THEN only the models pool moves: the other
/// three pools and every other field keep the value the loop booted with.
#[test]
fn test_tty_pool_model_refresh_replaces_only_models() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model_over_catalogs();
    let fresh = model_catalog().into_iter().skip(1).collect::<Vec<_>>();

    // -- Exec
    let effect = model.update(LoopMsg::ModelPool(fresh.clone()));

    // -- Check
    let expected = LoopModel::new(
        120,
        PickerPools::new(
            &fresh,
            &agent_catalog(),
            &session_catalog(),
            &theme_catalog(),
        ),
    );
    assert_eq!(effect, Effect::None, "a refresh moves no turn state");
    assert_eq!(model, expected, "only the models pool is the fresh one");
    Ok(())
}

/// WHEN a pool posting converts, THEN it becomes the same-named message carrying
/// the same rows.
#[test]
fn test_tty_pool_postings_round_trip() -> Result<()> {
    // -- Setup & Fixtures
    let models = model_catalog();
    let agents = agent_catalog();
    let sessions = session_catalog();
    let cases = [
        (
            LoopPosting::ModelPool(models.clone()),
            LoopMsg::ModelPool(models.clone()),
        ),
        (
            LoopPosting::AgentPool(agents.clone()),
            LoopMsg::AgentPool(agents.clone()),
        ),
        (
            LoopPosting::SessionPool(sessions.clone()),
            LoopMsg::SessionPool(sessions.clone()),
        ),
    ];

    // -- Exec & Check
    for (posting, expected) in cases {
        assert_eq!(posting.into_msg(), expected, "the rows ride unchanged");
    }
    Ok(())
}

/// WHEN `LoopMsg::AgentPool` folds, THEN only the agents pool moves.
#[test]
fn test_tty_pool_agent_refresh_replaces_only_agents() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model_over_catalogs();
    let fresh = vec![AgentPickerOption {
        name: "scribe".to_string(),
        description: None,
        display: "scribe".to_string(),
        builtin: true,
    }];

    // -- Exec
    let effect = model.update(LoopMsg::AgentPool(fresh.clone()));

    // -- Check
    let expected = LoopModel::new(
        120,
        PickerPools::new(
            &model_catalog(),
            &fresh,
            &session_catalog(),
            &theme_catalog(),
        ),
    );
    assert_eq!(effect, Effect::None, "a refresh moves no turn state");
    assert_eq!(model, expected, "only the agents pool is the fresh one");
    Ok(())
}

/// WHEN `LoopMsg::SessionPool` folds, THEN only the sessions pool moves.
#[test]
fn test_tty_pool_session_refresh_replaces_only_sessions() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model_over_catalogs();
    let fresh = vec![session("sess-9", None)];

    // -- Exec
    let effect = model.update(LoopMsg::SessionPool(fresh.clone()));

    // -- Check
    let expected = LoopModel::new(
        120,
        PickerPools::new(&model_catalog(), &agent_catalog(), &fresh, &theme_catalog()),
    );
    assert_eq!(effect, Effect::None, "a refresh moves no turn state");
    assert_eq!(model, expected, "only the sessions pool is the fresh one");
    Ok(())
}

/// WHEN a refresh is followed by an open, THEN the selector opens over the rows
/// the refresh delivered, for every pool a posting can replace.
#[test]
fn test_tty_pool_refresh_then_open_serves_fresh_rows() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        (
            LoopMsg::ModelPool(model_catalog().into_iter().skip(1).collect()),
            SelectorKind::Model,
            vec!["openai/gpt-5"],
        ),
        (
            LoopMsg::AgentPool(vec![AgentPickerOption {
                name: "scribe".to_string(),
                description: None,
                display: "scribe".to_string(),
                builtin: true,
            }]),
            SelectorKind::Agent,
            vec!["scribe"],
        ),
        (
            LoopMsg::SessionPool(vec![session("sess-9", None)]),
            SelectorKind::Session,
            vec!["sess-9"],
        ),
    ];

    // -- Exec & Check
    for (refresh, kind, expected) in cases {
        let mut model = model_over_catalogs();
        model.update(refresh);
        model.update(LoopMsg::Open(kind));
        let selector = model.selector().ok_or("the picker should be open")?;
        assert_eq!(
            selector
                .filtered()
                .iter()
                .map(|row| row.label.as_str())
                .collect::<Vec<_>>(),
            expected,
            "{kind:?} opens over the rows the posting delivered"
        );
    }
    Ok(())
}

/// WHEN the refreshed sessions carry different instants, THEN the pool keeps the
/// most-recent-first order the boot build gives it.
#[test]
fn test_tty_pool_session_refresh_keeps_recency_order() -> Result<()> {
    // -- Setup & Fixtures
    let now = chrono::Utc::now();
    let sessions = vec![
        session("no stamp", None),
        session("yesterday", Some(now - chrono::Duration::days(1))),
        session("today", Some(now)),
    ];
    let mut model = model_over_catalogs();

    // -- Exec
    model.update(LoopMsg::SessionPool(sessions));
    model.update(LoopMsg::Open(SelectorKind::Session));
    let selector = model.selector().ok_or("the picker should be open")?;
    let labels = selector
        .filtered()
        .iter()
        .map(|row| row.label.clone())
        .collect::<Vec<_>>();

    // -- Check
    assert_eq!(
        labels,
        vec!["today", "yesterday", "no stamp"],
        "the newest instant first, the undated last"
    );
    Ok(())
}

/// A session the store listed: its id and the instant it last changed.
fn session(id: &str, last_active: Option<chrono::DateTime<chrono::Utc>>) -> SessionInfo {
    SessionInfo {
        id: id.to_string(),
        message_count: 1,
        last_active,
        title: Some(id.to_string()),
        agent: None,
    }
}
