//! The pools the catalogs build: which rows each kind opens over, what a model row's
//! cells and section carry, and what a row's second step holds.

use agnt_kernel::ActiveModel;
use agnt_render::catalog::SessionDay;
use agnt_runtime::session::SessionInfo;

use crate::tty_loop::picker::PickerPools;
use crate::tty_loop::selector::{RowFacts, SelectorKind, SelectorStep};

use super::support::{carried, pools};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the model pool is built, THEN its rows are the catalog's identities, and
/// a row that lists levels carries that model's level pool.
#[test]
fn test_picker_pools_models_carry_their_levels() -> Result<()> {
    // -- Setup & Fixtures
    let pools = pools();

    // -- Exec
    let labels = pools
        .open(SelectorKind::Model)
        .filtered()
        .iter()
        .map(|row| row.label.clone())
        .collect::<Vec<_>>();
    let plain = pools
        .open(SelectorKind::Model)
        .filtered()
        .into_iter()
        .find(|row| row.label == "openai/gpt-5")
        .ok_or("the plain model should be in the pool")?
        .step
        .clone();

    // -- Check
    assert_eq!(
        labels,
        vec!["anthropic/claude-sonnet-4", "openai/gpt-5"],
        "the identity is the label, so the mode applies what the user saw"
    );
    assert!(plain.is_none(), "a model with no level confirms directly");
    Ok(())
}

/// WHEN a model lists levels, THEN its carried pool is Default first and then the
/// levels the catalog row named, each labelled with the identity it applies.
#[test]
fn test_picker_pools_level_rows_are_the_tui_contract() -> Result<()> {
    // -- Setup & Fixtures
    let identity = "anthropic/claude-sonnet-4";

    // -- Exec
    let (kind, labels) = carried(identity)?;

    // -- Check
    assert_eq!(kind, SelectorKind::ModelLevel);
    assert_eq!(
        labels,
        vec![
            ActiveModel::new(identity).identity(),
            format!("{identity}#low"),
            format!("{identity}#high"),
        ]
    );
    Ok(())
}

/// WHEN the model pool is built, THEN a row's label is the identity the mode
/// applies, the sentence beside it is empty — the provider's friendly name is the
/// section head, not the row's text — and the facts its table cells draw travel
/// with it.
#[test]
fn test_picker_pools_model_rows_carry_the_cells_not_the_display() -> Result<()> {
    // -- Setup & Fixtures
    let selector = pools().open(SelectorKind::Model);

    // -- Exec
    let rows = selector
        .filtered()
        .iter()
        .map(|row| (row.label.clone(), row.summary.clone(), row.facts.clone()))
        .collect::<Vec<_>>();

    // -- Check
    let (label, summary, facts) = rows.first().ok_or("a model row")?;
    let Some(RowFacts::Model(facts)) = facts else {
        return Err("a model row carries its cells".into());
    };
    assert_eq!(
        label, "anthropic/claude-sonnet-4",
        "the identity is the label"
    );
    assert_eq!(summary, "", "the friendly name is not drawn beside it");
    assert_eq!(facts.provider, "anthropic", "the section's key");
    assert_eq!(facts.title, "Zed Labs", "the section's head");
    assert_eq!(facts.context_window, Some(200_000));
    assert_eq!(facts.cost.map(|cost| cost.input), Some(3.0));
    assert!(facts.configured, "the config declares this model");
    Ok(())
}

/// WHEN the query names a provider's friendly name, THEN the row it titles is the
/// one the query leaves: the name is findable without being drawn.
#[test]
fn test_picker_pools_model_query_covers_the_friendly_name() -> Result<()> {
    // -- Setup & Fixtures
    let mut selector = pools().open(SelectorKind::Model);

    // -- Exec
    selector.set_query("zed");
    let rows = selector
        .filtered()
        .iter()
        .map(|row| row.label.clone())
        .collect::<Vec<_>>();

    // -- Check
    assert_eq!(
        rows,
        vec!["anthropic/claude-sonnet-4"],
        "only the row whose provider is titled Zed Labs survives"
    );
    assert!(
        !rows.iter().any(|label| label.contains("Zed")),
        "the friendly name is matched, never spelled into the row"
    );
    Ok(())
}

/// WHEN the agent pool is built, THEN its rows are the persona names with the sentences
/// their Description cells draw, and an absent sentence is an empty cell.
#[test]
fn test_picker_pools_agents_are_names_with_their_sentence() -> Result<()> {
    // -- Setup & Fixtures
    let selector = pools().open(SelectorKind::Agent);

    // -- Exec
    let mut rows = Vec::new();
    for row in selector.filtered() {
        let Some(RowFacts::Agent(facts)) = &row.facts else {
            return Err("a persona row carries its cells".into());
        };
        rows.push((
            row.label.clone(),
            row.summary.clone(),
            facts.description.clone(),
        ));
    }

    // -- Check
    assert_eq!(
        rows,
        vec![
            (
                "reviewer".to_string(),
                String::new(),
                "reads a diff and says no".to_string()
            ),
            ("scribe".to_string(), String::new(), String::new()),
        ],
        "the name is the label, the sentence is a cell, and nothing is drawn twice"
    );
    Ok(())
}

/// WHEN the session pool is built, THEN its rows are the session ids with the days they
/// group under and the stored titles their cells draw, and an untitled session keeps an
/// empty cell.
#[test]
fn test_picker_pools_sessions_are_ids_with_their_title() -> Result<()> {
    // -- Setup & Fixtures
    let selector = pools().open(SelectorKind::Session);

    // -- Exec
    let rows = selector
        .filtered()
        .iter()
        .map(|row| {
            let title = match &row.facts {
                Some(RowFacts::Session(facts)) => facts.title.clone(),
                _ => None,
            };
            (row.label.clone(), title)
        })
        .collect::<Vec<_>>();

    // -- Check
    assert_eq!(
        rows,
        vec![
            ("sess-7".to_string(), Some("the plan".to_string())),
            ("sess-8".to_string(), None),
        ]
    );
    Ok(())
}

/// WHEN the session catalog is read, THEN its rows are ordered most recent first, so a
/// day's sessions are contiguous, and the rows with no recorded instant follow them: a
/// head groups a run, so the order is what makes the heads say the truth.
#[test]
fn test_picker_pools_sessions_are_ordered_most_recent_first() -> Result<()> {
    // -- Setup & Fixtures
    let now = chrono::Utc::now();
    let sessions = vec![
        session("no stamp", None),
        session("yesterday", Some(now - chrono::Duration::days(1))),
        session("today", Some(now)),
        session("old", Some(now - chrono::Duration::days(30))),
    ];

    // -- Exec
    let pools = PickerPools::new(&[], &[], &sessions, &[]);
    let labels = pools
        .open(SelectorKind::Session)
        .filtered()
        .iter()
        .map(|row| row.label.clone())
        .collect::<Vec<_>>();

    // -- Check
    assert_eq!(
        labels,
        vec!["today", "yesterday", "old", "no stamp"],
        "the newest first, the undated last"
    );
    Ok(())
}

/// WHEN two sessions fall on one day, THEN the newer of the two reads first: the rows are
/// ordered by the instant and not by the day, so a day's sessions read as the TUI's do and
/// "most recent first" holds within a day.
#[test]
fn test_picker_pools_sessions_are_ordered_inside_a_day_by_recency() -> Result<()> {
    // -- Setup & Fixtures
    use chrono::{Datelike, TimeZone};

    let day = chrono::Local::now().date_naive();
    let at = |hour: u32| -> Result<chrono::DateTime<chrono::Utc>> {
        let local = chrono::Local
            .with_ymd_and_hms(day.year(), day.month(), day.day(), hour, 0, 0)
            .single()
            .ok_or("an hour of the day")?;
        Ok(local.with_timezone(&chrono::Utc))
    };
    let sessions = vec![
        session("morning", Some(at(9)?)),
        session("evening", Some(at(20)?)),
        session("noon", Some(at(12)?)),
    ];

    // -- Exec
    let pools = PickerPools::new(&[], &[], &sessions, &[]);
    let selector = pools.open(SelectorKind::Session);
    let rows = selector.filtered();
    let labels: Vec<String> = rows.iter().map(|row| row.label.clone()).collect();
    let days: Vec<Option<SessionDay>> = rows
        .iter()
        .map(|row| match &row.facts {
            Some(RowFacts::Session(facts)) => facts.day,
            _ => None,
        })
        .collect();

    // -- Check
    assert_eq!(
        labels,
        vec!["evening", "noon", "morning"],
        "the newest instant first, inside one day"
    );
    let same_day = Some(SessionDay::of(at(9)?));
    assert!(
        days.iter().all(|day| *day == same_day),
        "one day, three instants: the order is the instant's, not the day's"
    );
    Ok(())
}

/// A session the store listed: its id, and the instant it last changed.
fn session(id: &str, last_active: Option<chrono::DateTime<chrono::Utc>>) -> SessionInfo {
    SessionInfo {
        id: id.to_string(),
        message_count: 1,
        last_active,
        title: Some(id.to_string()),
        agent: None,
    }
}

/// WHEN the palette pool is built, THEN the commands that switch something open a
/// picker and the rest confirm, and the rows stay in the host's standing order.
#[test]
fn test_picker_pools_palette_commands_name_what_they_open() -> Result<()> {
    // -- Setup & Fixtures
    let selector = PickerPools::default().open(SelectorKind::Palette);

    // -- Exec
    let opens: Vec<(String, Option<SelectorKind>)> = selector
        .filtered()
        .iter()
        .map(|row| {
            let opens = match &row.step {
                Some(SelectorStep::Catalog(kind)) => Some(*kind),
                _ => None,
            };
            (row.label.clone(), opens)
        })
        .collect();

    // -- Check
    assert_eq!(opens.len(), 13, "every host command is a row");
    assert_eq!(
        opens
            .iter()
            .filter(|(_, opens)| opens.is_some())
            .cloned()
            .collect::<Vec<_>>(),
        vec![
            ("/models".to_string(), Some(SelectorKind::Model)),
            ("/agent".to_string(), Some(SelectorKind::Agent)),
            ("/session".to_string(), Some(SelectorKind::Session)),
            ("/theme".to_string(), Some(SelectorKind::Theme)),
        ],
        "the four picker-backed commands open their pool"
    );
    Ok(())
}

/// WHEN the theme pool is built, THEN its rows are the canonical names the
/// preference file holds, in the order the render layer lists them.
#[test]
fn test_picker_pools_themes_are_the_canonical_names() -> Result<()> {
    // -- Setup & Fixtures
    let selector = pools().open(SelectorKind::Theme);

    // -- Exec
    let labels = selector
        .filtered()
        .iter()
        .map(|row| row.label.clone())
        .collect::<Vec<_>>();

    // -- Check
    assert_eq!(
        labels,
        vec!["catppuccin-mocha".to_string(), "nord".to_string()],
        "the row is the value a confirm writes back"
    );
    Ok(())
}
