//! Session persistence for `dispatch::run_agent`.
//!
//! The decision under test is the resolver's: a run whose input names no
//! `--session` still gets a session of its own in every terminal mode, so a
//! single turn writes the transcript a relaunch can list.

use super::*;

use agnt_runtime::session::prefix::dir_prefix;
use agnt_runtime::session::{RigStoreConfig, StoreType};

// region:    --- Tests

/// WHEN `agent --mode tty` runs one turn with no `--session`, THEN the run SHALL
/// resolve a session of its own and leave the turn persisted under a
/// `{prefix}-{timestamp}` id.
#[tokio::test]
#[serial_test::serial]
async fn test_integration_agent_tty_run_without_session_persists_a_transcript() -> Result<()> {
    // -- Setup & Fixtures
    let env = support::TestEnv::new().await?;
    env.write_default_config()?;
    agnt_testkit::mount_text_response(env.llm(), "hello from mock", None).await;
    let cli = support::parse_cli(&["--mode", "tty", "hello"])?;

    // -- Exec
    dispatch::run_agent(&cli.args, cli.prompt.clone(), &cli.ui)
        .await
        .map_err(|e| format!("the sessionless tty turn must complete: {e}"))?;

    // -- Check: the run persisted exactly one session, named by the cwd prefix
    // and the minted stamp.
    let rig = RigStoreConfig::new(StoreType::Sqlite);
    let ids = rig.session_ids().await?;
    assert_eq!(
        ids.len(),
        1,
        "a tty run must persist one session; got: {ids:?}"
    );
    let id = ids.first().ok_or("should have persisted a session")?;
    let prefix = dir_prefix(&std::env::current_dir()?);
    let bare = id.strip_prefix(&format!("{prefix}-")).ok_or_else(|| {
        format!("the persisted id must carry the cwd prefix '{prefix}-'; got: {id}")
    })?;
    assert!(
        is_session_stamp(bare),
        "the persisted id must carry a minted stamp; got: {id}"
    );

    // -- Check: the persisted log holds the turn's conversation.
    let view = rig.view(id).await?;
    assert!(
        !view.messages.is_empty(),
        "the session's rig log must hold the turn; got: {}",
        view.messages.len()
    );

    // -- Check: the listing every picker reads counts that turn, so a relaunch
    // lists the session instead of skipping it as an empty log.
    let meta = rig.listing(id).await?;
    assert!(
        meta.messages > 0,
        "the session listing must count the turn; got: {}",
        meta.messages
    );
    Ok(())
}

// endregion:    --- Tests

// region:    --- Test Support

/// Whether `bare` reads as [`generate_session_id`]'s stamp:
/// `YYYYMMDD-HHMMSS-<micros>`.
///
/// [`generate_session_id`]: agnt_runtime::session::generate_session_id
fn is_session_stamp(bare: &str) -> bool {
    let digits = |part: &&str| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
    let parts: Vec<&str> = bare.split('-').collect();
    parts.len() == 3
        && parts.iter().all(digits)
        && parts.first().is_some_and(|date| date.len() == 8)
        && parts.get(1).is_some_and(|clock| clock.len() == 6)
}

// endregion:    --- Test Support
