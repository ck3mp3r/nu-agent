//! The info panel's decision table: which surface takes the composer's place, what a key
//! does to the panel that is open, and what the panel's press asks the mode for.
//!
//! The panel is one state for five read commands, so the table is one row per kind and one
//! row per key class: the two interactive tables answer the highlight, the filter, and — for
//! `/mcp` — the toggle, and the three static panels answer only `Esc`.

use agnt_runtime::protocol::skills::{DiscoverableSkill, SkillSource};
use agnt_runtime::tools::mcp::runtime::McpServerLifecycle;

use crate::tty_loop::effect::Effect;
use crate::tty_loop::facts::{PluginCell, SessionFacts};
use crate::tty_loop::model::{LoopModel, McpToggle, Overlay, PanelData, PanelState};
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::test::support::{key, model, type_text};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// One server, as the runtime projects it.
fn server(name: &str, enabled: bool, connected: bool) -> McpServerLifecycle {
    McpServerLifecycle {
        name: name.to_string(),
        configured: true,
        enabled,
        connected,
        connecting: false,
        visible_tool_names: Vec::new(),
        failure_reason: None,
    }
}

/// Three servers: one up, one off, one whose connect failed.
fn servers() -> Vec<McpServerLifecycle> {
    vec![
        server("alpha", true, true),
        server("beta", false, false),
        server("gamma", true, false),
    ]
}

/// Two plugins: one that loaded and one the host skipped.
fn plugins() -> Vec<PluginCell> {
    vec![
        PluginCell::Loaded {
            name: "planner".to_string(),
            version: "1.2.0".to_string(),
            capabilities: Vec::new(),
            tools: Vec::new(),
            commands: Vec::new(),
        },
        PluginCell::Skipped {
            name: "broken".to_string(),
            error: "manifest declares no name".to_string(),
        },
    ]
}

/// One discoverable skill.
fn skills() -> Vec<DiscoverableSkill> {
    vec![DiscoverableSkill {
        name: "alpha".to_string(),
        source: SkillSource::Local,
        description: None,
    }]
}

/// The message that opens each panel, and the read it must hold.
fn panel_messages() -> Vec<(LoopMsg, PanelData)> {
    vec![
        (LoopMsg::Help, PanelData::Help),
        (
            LoopMsg::StatusBlock(SessionFacts::default()),
            PanelData::Status(Box::default()),
        ),
        (LoopMsg::McpBlock(servers()), PanelData::Mcp(servers())),
        (LoopMsg::SkillsBlock(skills()), PanelData::Skills(skills())),
        (
            LoopMsg::PluginsBlock(plugins()),
            PanelData::Plugins(plugins()),
        ),
    ]
}

/// A loop with `msg` already folded into it.
fn with(msg: LoopMsg) -> LoopModel {
    let mut model = model();
    model.update(msg);
    model
}

/// A loop with the `/mcp` panel open over [`servers`].
fn mcp_panel() -> LoopModel {
    with(LoopMsg::McpBlock(servers()))
}

/// The open panel.
fn panel(model: &LoopModel) -> Result<&PanelState> {
    match model.overlay() {
        Some(Overlay::Panel(panel)) => Ok(panel),
        _ => Err("the panel should be open".into()),
    }
}

/// The names of the rows the open panel's filter leaves.
fn visible(model: &LoopModel) -> Result<Vec<String>> {
    Ok(panel(model)?
        .visible_servers()
        .iter()
        .map(|server| server.name.clone())
        .collect())
}

// endregion:    --- Fixtures

// region:    --- The occupying surface

/// WHEN a read command's block arrives, THEN the panel it names takes the composer's place:
/// the overlay predicate is true, and the panel holds exactly the read the command posted.
#[test]
fn test_model_panel_a_block_message_takes_the_composers_place() -> Result<()> {
    for (message, expected) in panel_messages() {
        // -- Setup & Fixtures
        let mut model = model();
        assert!(!model.overlay_open(), "nothing occupies the place at start");

        // -- Exec
        let effect = model.update(message);

        // -- Check
        assert_eq!(effect, Effect::None);
        assert!(
            model.overlay_open(),
            "the {expected:?} panel takes the place"
        );
        assert_eq!(
            panel(&model)?.data(),
            &expected,
            "the panel holds the read the command posted"
        );
    }
    Ok(())
}

/// WHEN `Esc` arrives, THEN the panel closes and the composer's place is free again: the
/// frame returns exactly because the overlay predicate turned false.
#[test]
fn test_model_panel_escape_closes_and_frees_the_composers_place() -> Result<()> {
    for (message, expected) in panel_messages() {
        // -- Setup & Fixtures
        let mut model = with(message);

        // -- Exec
        let effect = key(&mut model, LoopKey::Esc);

        // -- Check
        assert_eq!(effect, Effect::None);
        assert!(!model.overlay_open(), "the {expected:?} panel closed");
        assert!(model.overlay().is_none(), "nothing stands in the place");
    }
    Ok(())
}

/// WHEN `Ctrl-C` arrives while a panel is open, THEN the panel closes and no quit is armed:
/// a surface the user opened is closed by the key that closes every surface.
#[test]
fn test_model_panel_ctrl_c_closes_without_arming_the_quit() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = mcp_panel();

    // -- Exec
    let effect = key(&mut model, LoopKey::CtrlC);

    // -- Check
    assert_eq!(effect, Effect::None, "the press closes, it does not quit");
    assert!(!model.overlay_open());
    assert!(
        !model.quit_confirmation_armed(),
        "closing a panel never arms the quit confirmation"
    );
    Ok(())
}

// endregion:    --- The occupying surface

// region:    --- The interactive tables

/// WHEN `Up` and `Down` arrive, THEN the highlight moves over the rows the filter leaves and
/// clamps at both ends.
#[test]
fn test_model_panel_highlight_moves_and_clamps() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = mcp_panel();
    assert_eq!(
        panel(&model)?.selected(),
        Some(0),
        "the panel opens on row 0"
    );

    // -- Exec & Check: down past the last row stays on it.
    for _ in 0..5 {
        key(&mut model, LoopKey::Down);
    }
    assert_eq!(
        panel(&model)?.selected(),
        Some(2),
        "clamped at the last row"
    );

    // -- Exec & Check: up past the first row stays on it.
    for _ in 0..5 {
        key(&mut model, LoopKey::Up);
    }
    assert_eq!(
        panel(&model)?.selected(),
        Some(0),
        "clamped at the first row"
    );
    Ok(())
}

/// WHEN a letter arrives, THEN the filter narrows the rows and the draft is untouched: the
/// panel owns its own query, so the composer keeps nothing of it.
#[test]
fn test_model_panel_filter_narrows_the_rows_and_leaves_the_draft() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = mcp_panel();
    key(&mut model, LoopKey::Down);

    // -- Exec
    type_text(&mut model, "gam");

    // -- Check
    assert_eq!(panel(&model)?.filter(), "gam");
    assert_eq!(visible(&model)?, vec!["gamma"], "one row survives");
    assert_eq!(
        panel(&model)?.selected(),
        Some(0),
        "a narrowed table re-opens on its first row"
    );
    assert!(
        model.composer().draft().is_empty(),
        "the draft is untouched"
    );

    // -- Exec: a backspace widens the filter by one character, and the rows it leaves are the
    // ones that name the remaining letters in order.
    key(&mut model, LoopKey::Backspace);

    // -- Check
    assert_eq!(panel(&model)?.filter(), "ga");
    assert_eq!(visible(&model)?, vec!["gamma"]);

    // -- Exec: the filter folds case, so an upper-case query narrows the same rows.
    key(&mut model, LoopKey::Backspace);
    key(&mut model, LoopKey::Backspace);
    type_text(&mut model, "GAM");

    // -- Check
    assert_eq!(visible(&model)?, vec!["gamma"]);
    Ok(())
}

/// WHEN `Enter` or `Space` arrives with `/mcp` open, THEN the press asks the mode to toggle
/// the highlighted server, to the state the panel's own rule names: up or failed is asked
/// off, and off is asked on.
#[test]
fn test_model_panel_toggle_asks_for_the_highlighted_servers_opposite() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = mcp_panel();

    // -- Exec & Check: an enabled server is asked off.
    let effect = key(&mut model, LoopKey::Enter);
    assert_eq!(
        effect,
        Effect::ToggleMcp(McpToggle {
            name: "alpha".to_string(),
            enable: false,
        })
    );

    // -- Exec & Check: a disabled one is asked on, and space is the same press.
    key(&mut model, LoopKey::Down);
    let effect = key(&mut model, LoopKey::Char(' '));
    assert_eq!(
        effect,
        Effect::ToggleMcp(McpToggle {
            name: "beta".to_string(),
            enable: true,
        })
    );

    // -- Exec & Check: a failed server is asked off, the state the panel turns it to.
    key(&mut model, LoopKey::Down);
    let effect = key(&mut model, LoopKey::Enter);
    assert_eq!(
        effect,
        Effect::ToggleMcp(McpToggle {
            name: "gamma".to_string(),
            enable: false,
        })
    );
    Ok(())
}

/// WHEN the mode answers a toggle with the refreshed table, THEN the panel keeps its filter
/// and the row the user stood on: the panel a press left is the panel the answer paints.
#[test]
fn test_model_panel_refresh_keeps_the_filter_and_the_row() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = mcp_panel();
    type_text(&mut model, "a");
    key(&mut model, LoopKey::Down);
    let before = panel(&model)?.selected();

    // -- Exec: the refreshed read arrives with the toggled server disabled.
    let refreshed = vec![
        server("alpha", true, true),
        server("beta", true, false),
        server("gamma", true, false),
    ];
    model.update(LoopMsg::McpBlock(refreshed));

    // -- Check
    assert_eq!(panel(&model)?.filter(), "a", "the filter survives the read");
    assert_eq!(
        panel(&model)?.selected(),
        before,
        "the row survives the read"
    );
    assert_eq!(visible(&model)?.len(), 3, "every row still shows");
    Ok(())
}

/// WHEN `/plugins` is open, THEN the highlight and the filter reach it and `Enter`/`Space` is
/// no press: the table is read-only, so nothing in it may change.
#[test]
fn test_model_panel_plugins_answers_the_filter_and_no_action_key() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = with(LoopMsg::PluginsBlock(plugins()));

    // -- Exec & Check: the action keys are no press.
    assert_eq!(key(&mut model, LoopKey::Enter), Effect::None);
    assert_eq!(key(&mut model, LoopKey::Char(' ')), Effect::None);
    assert_eq!(
        panel(&model)?.filter(),
        "",
        "the action key is no character of the filter"
    );

    // -- Exec & Check: the filter and the highlight do reach it.
    type_text(&mut model, "bro");
    assert_eq!(panel(&model)?.filter(), "bro");
    assert_eq!(
        panel(&model)?.visible_plugins().len(),
        1,
        "one plugin survives the filter"
    );
    key(&mut model, LoopKey::Backspace);
    key(&mut model, LoopKey::Backspace);
    key(&mut model, LoopKey::Backspace);
    key(&mut model, LoopKey::Down);
    assert_eq!(panel(&model)?.selected(), Some(1));
    Ok(())
}

// endregion:    --- The interactive tables

// region:    --- The static panels

/// WHEN a static panel is open, THEN no navigation key reaches it: `Up`, `Down`, a letter,
/// and `Backspace` move nothing, and `Esc` still closes it.
#[test]
fn test_model_panel_static_panels_answer_only_escape() -> Result<()> {
    // -- Setup & Fixtures
    let static_panels = [
        LoopMsg::Help,
        LoopMsg::StatusBlock(SessionFacts::default()),
        LoopMsg::SkillsBlock(skills()),
    ];

    // -- Exec & Check
    for message in static_panels {
        let mut model = with(message);
        let keys = [
            LoopKey::Up,
            LoopKey::Down,
            LoopKey::Char('a'),
            LoopKey::Backspace,
            LoopKey::Enter,
            LoopKey::Char(' '),
        ];
        for press in keys {
            assert_eq!(key(&mut model, press), Effect::None);
            let open = panel(&model)?;
            assert_eq!(open.filter(), "", "no character reaches a static filter");
            assert_eq!(open.selected(), None, "a static panel highlights nothing");
        }
        key(&mut model, LoopKey::Esc);
        assert!(!model.overlay_open(), "Esc still closes it");
    }
    Ok(())
}

// endregion:    --- The static panels

// region:    --- The one non-modal surface

/// WHEN `/stats` toggles the band, THEN no overlay opens: the band paints beside the
/// composer and the frame stays, which is the one boundary of the composer-hidden rule.
#[test]
fn test_model_panel_stats_band_leaves_the_composer_in_place() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();

    // -- Exec
    let effect = model.update(LoopMsg::ToggleStats);

    // -- Check
    assert_eq!(effect, Effect::None);
    assert!(model.stats_visible(), "the band is on");
    assert!(
        !model.overlay_open(),
        "the band is no occupying surface: the composer stays"
    );
    Ok(())
}

// endregion:    --- The one non-modal surface
