//! The `/skills` panel's goldens: the panel's head and one row per skill, and the sentence
//! it prints when the catalog is empty.

use agnt_runtime::protocol::skills::{DiscoverableSkill, SkillSource};

use crate::tty_loop::LoopPaint;
use crate::tty_loop::paint::display_width;
use crate::view::TtyView;

use super::support::{skill, skills_width};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN `/skills` paints, THEN the panel is its body: its title, the head above the rows,
/// and one row per skill — the name, the source it came from, and the sentence it declares
/// — in the order discovery reported.
#[test]
fn test_panel_skills_paints_the_panel_rows() -> Result<()> {
    // -- Setup & Fixtures
    let skills = [
        skill("alpha", SkillSource::Local, Some("does a thing")),
        skill("beta", SkillSource::Home, Some("does another")),
        skill("zeta", SkillSource::Home, None),
    ];

    // -- Exec
    let rows = skills.panel_rows("", None, skills_width(), &LoopPaint::default());

    // -- Check
    assert_eq!(
        rows,
        vec![
            "Skills",
            "Discoverable skills",
            "- alpha (local) \u{2014} does a thing",
            "- beta (home) \u{2014} does another",
            "- zeta (home)",
        ]
    );
    Ok(())
}

/// WHEN discovery found nothing, THEN the panel prints its own words instead of a head over
/// an empty list.
#[test]
fn test_panel_skills_states_an_empty_catalog() -> Result<()> {
    // -- Exec
    let skills: Vec<DiscoverableSkill> = Vec::new();
    let rows = skills.panel_rows("", None, skills_width(), &LoopPaint::default());

    // -- Check
    assert_eq!(rows, vec!["Skills", "No discoverable skills available."]);
    Ok(())
}

/// WHEN a skill's sentence runs past the paint width, THEN its row is cut with an ellipsis,
/// and no row reaches past the paint width at any width the surface may be given.
#[test]
fn test_panel_skills_fits_every_paint_width() -> Result<()> {
    // -- Setup & Fixtures
    let skills = [skill(
        "alpha",
        SkillSource::Local,
        Some("a sentence long enough to run past a narrow terminal"),
    )];

    // -- Exec & Check
    for width in 1..=120 {
        let rows = skills.panel_rows("", None, width, &LoopPaint::default());
        assert!(
            rows.iter().all(|row| display_width(row) <= width),
            "every row fits {width} columns: {rows:?}"
        );
    }

    // -- Check: the cut says it was cut.
    let cut = skills.panel_rows("", None, 24, &LoopPaint::default());
    assert!(
        cut[2].ends_with('\u{2026}'),
        "a row that did not fit says so: {:?}",
        cut[2]
    );
    Ok(())
}

/// WHEN a key reaches a read-only panel, THEN neither a filter nor a highlight moves a row:
/// the panel is handed both and draws the same body.
#[test]
fn test_panel_skills_answers_no_filter_and_no_highlight() -> Result<()> {
    // -- Setup & Fixtures
    let skills = [skill("alpha", SkillSource::Local, None)];

    // -- Exec
    let quiet = skills.panel_rows("", None, skills_width(), &LoopPaint::default());
    let pressed = skills.panel_rows("alp", Some(0), skills_width(), &LoopPaint::default());

    // -- Check
    assert_eq!(pressed, quiet, "a read-only panel's rows never move");
    Ok(())
}
