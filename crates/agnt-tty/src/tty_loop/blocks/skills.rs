//! The `/skills` panel: the Skills table's rows, painted in the composer's place.
//!
//! The panel's body is a head and one row per skill — the name, the source it came
//! from, and the sentence it declares — or the sentence it prints when discovery
//! found nothing. The catalog arrives in discovery's order, which is the panel's
//! order, so the panel re-sorts nothing.
//!
//! The panel is read-only: its rows answer no key but `Esc`, so it carries no controls
//! line and no highlight, and the filter it is handed is always empty.

use agnt_render::catalog::panel::{SKILLS_EMPTY_STATE, SKILLS_HEAD, SKILLS_TITLE};
use agnt_render::transcript::ir::{ContentLine, StyleHint};
use agnt_runtime::protocol::skills::DiscoverableSkill;

use crate::tty_loop::LoopPaint;
use crate::tty_loop::view::support::ellipsize;
use crate::view::TtyView;

// region:    --- TtyView

impl TtyView for [DiscoverableSkill] {
    /// The `/skills` panel: the panel's title, its head, and one row per skill — or the
    /// words the panel prints when the catalog is empty. The two keys a table may answer
    /// are no press here, so neither the filter nor the highlight moves a row.
    fn panel_rows(
        &self,
        _filter: &str,
        _selected: Option<usize>,
        width: usize,
        paint: &LoopPaint,
    ) -> Vec<String> {
        let mut rows = Vec::with_capacity(self.len() + 2);
        rows.push(painted(SKILLS_TITLE, StyleHint::Muted, paint, width));
        if self.is_empty() {
            rows.push(painted(SKILLS_EMPTY_STATE, StyleHint::Muted, paint, width));
            return rows;
        }
        rows.push(painted(SKILLS_HEAD, StyleHint::Muted, paint, width));
        rows.extend(self.iter().map(|skill| skill_row(skill, width, paint)));
        rows
    }
}

// endregion: --- TtyView

// region:    --- Support

/// One skill's row: the panel's list row — the name, the source it came from, and
/// the sentence it declares when it declares one.
fn skill_row(skill: &DiscoverableSkill, width: usize, paint: &LoopPaint) -> String {
    let suffix = skill
        .description
        .as_deref()
        .map(|description| format!(" — {description}"))
        .unwrap_or_default();
    let row = format!("- {} ({}){suffix}", skill.name, skill.source.label());
    painted(&row, StyleHint::Normal, paint, width)
}

/// One row painted in `hint` and cut to the paint width: the seam decides the
/// bytes, and a colours-off paint is the text alone.
fn painted(row: &str, hint: StyleHint, paint: &LoopPaint, width: usize) -> String {
    let row = ellipsize(row, width);
    ContentLine::single(row, hint).styled_line(paint.use_color, &paint.theme)
}

// endregion: --- Support
