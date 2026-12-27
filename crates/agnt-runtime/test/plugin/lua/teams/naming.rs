//! The team name fold and the member key: the two names the plugin derives before
//! it touches a multiplexer.

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::support::Result;
use super::fixtures::{PaneState, probe_engine, raised_sentence};

// region:    --- Constants

/// The probe that hands the name fold out, over the shipped `team` module.
const NAME_PROBE: &str = "local team = require(\"team\")\nfunction probe_name(label) return team.name_from_label(label) end";

/// The probe that hands the member key out, for the same reason.
const KEY_PROBE: &str = "local team = require(\"team\")\nfunction probe_key(persona, taken) return team.member_key(persona, taken) end";

// endregion: --- Constants

// region:    --- Tests

/// WHEN the Lua name fold is given the labels the nu original folded, THEN THE
/// answers SHALL equal the ones the nu function gave: seeded by running
/// `team_name_from_label` in `plugins/nu/teams/team.nu` once.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_name_fold_matches_the_nushell_original() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let _pane = PaneState::under(&temp.path().join("cache"), "session-n1", "pane-n1");
    let engine = probe_engine(&temp, NAME_PROBE)?;
    let seeds = [
        ("Hello, World!", "hello-world"),
        ("  --odd--label--  ", "odd-label"),
        ("abcdefghijklmnopqrstuvwx", "abcdefghijklmnopqrstuvwx"),
        (
            "alpha-bravo-charlie-delta-echo-foxtrot-x1",
            "alpha-bravo-charlie-delta-echo-foxtrot-x",
        ),
        ("dev_2+3", "dev-2-3"),
    ];

    // -- Exec & Check
    for (label, expected) in seeds {
        let answer = engine
            .eval_command("probe_name", json!({ "label": label }), EvalClass::Tool)
            .await?;
        assert_eq!(
            answer,
            json!(expected),
            "the fold of `{label}` must equal the nu twin's answer"
        );
    }
    Ok(())
}

/// WHEN the fold's 40-character cap lands on a hyphen, THEN THE trim after the cap
/// SHALL take it off again: the label is 39 `a`s, a space and `tail`, and the nu
/// original answers the 39 `a`s alone.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_name_fold_trims_a_hyphen_the_cap_leaves_at_the_edge() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let _pane = PaneState::under(&temp.path().join("cache"), "session-n2", "pane-n2");
    let engine = probe_engine(&temp, NAME_PROBE)?;
    let label = format!("{} tail", "a".repeat(39));

    // -- Exec
    let answer = engine
        .eval_command("probe_name", json!({ "label": label }), EvalClass::Tool)
        .await?;

    // -- Check
    assert_eq!(
        answer,
        json!("a".repeat(39)),
        "the 40th character is the folded hyphen, and the trim after the cap takes it off"
    );
    Ok(())
}

/// WHEN a label folds away, THEN THE fold SHALL raise the sentence the nu twin
/// writes, word for word.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_name_fold_refuses_a_label_with_no_legal_characters() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let _pane = PaneState::under(&temp.path().join("cache"), "session-n3", "pane-n3");
    let engine = probe_engine(&temp, NAME_PROBE)?;

    // -- Exec
    let failure = engine
        .eval_command("probe_name", json!({ "label": "!!!" }), EvalClass::Tool)
        .await
        .err()
        .ok_or("a label that folds away must be refused")?;

    // -- Check
    assert_eq!(
        raised_sentence(&failure)?,
        "label has no name-legal characters: !!!",
        "the refusal must be the sentence the nu twin writes"
    );
    Ok(())
}

/// WHEN the member key is asked for a persona no member holds, THEN THE answer
/// SHALL be the persona; WHEN a member holds it, THEN THE first free ordinal
/// suffix SHALL follow.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_member_key_picks_the_first_free_ordinal() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let _pane = PaneState::under(&temp.path().join("cache"), "session-n4", "pane-n4");
    let engine = probe_engine(&temp, KEY_PROBE)?;
    let cases = [
        (json!([]), "developer"),
        (json!(["researcher"]), "developer"),
        (json!(["developer"]), "developer-2"),
        (json!(["developer", "developer-2"]), "developer-3"),
    ];

    // -- Exec & Check
    for (taken, expected) in cases {
        let answer = engine
            .eval_command(
                "probe_key",
                json!({ "persona": "developer", "taken": taken }),
                EvalClass::Tool,
            )
            .await?;
        assert_eq!(
            answer,
            json!(expected),
            "a persona taken {taken} must answer the key `{expected}`"
        );
    }
    Ok(())
}

// endregion: --- Tests
