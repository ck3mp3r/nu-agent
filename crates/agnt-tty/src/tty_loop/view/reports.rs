//! The rows a switch or an unrun command leaves above the frame: one datum per
//! report, read as what the loop did with it.

use agnt_render::transcript::ir::{ContentLine, Span, StyleHint};

use crate::tty_loop::LoopPaint;
use crate::tty_loop::report::{AttachedSession, SwitchReport};
use crate::view::TtyView;

// region:    --- Functions

/// The row a submission this surface does not run paints: the confirmed command,
/// or the typed line no row covered.
///
/// The line is named, because the row is the only thing that tells the user the
/// submission became something other than a turn.
pub(crate) fn view_command_unrun(label: &str, paint: &LoopPaint) -> String {
    let line = ContentLine::single(
        format!("{label} is not run by this surface"),
        StyleHint::Muted,
    );
    line.styled_line(paint.use_color, &paint.theme)
}

/// The rows a confirmed picker row's switch leaves, top to bottom.
///
/// A switch that applied paints nothing: the status line under the composer already
/// names the model, the persona, and the session the surface runs as, so a row
/// repeating it is noise, and a theme switch's confirmation is the new colors
/// themselves. A session switch is the one that moves the surface, so the transcript
/// the attached session carries paints: it is the content the user is now talking
/// into. A switch that applied nothing names the reason, exactly as the log line
/// does — a confirmed row never clears in silence.
pub(crate) fn view_switch_report(report: &SwitchReport, paint: &LoopPaint) -> Vec<String> {
    let rows = match report {
        SwitchReport::Model(Ok(_)) | SwitchReport::Agent(Ok(_)) | SwitchReport::Theme(Ok(_)) => {
            Vec::new()
        }
        SwitchReport::Session(Ok(attached)) => session_rows(attached),
        SwitchReport::Model(Err(reason)) => {
            vec![tag_row("[model]", "switched nothing: ", Some(reason))]
        }
        SwitchReport::Agent(Err(reason)) => {
            vec![tag_row("[agent]", "switched nothing: ", Some(reason))]
        }
        SwitchReport::Session(Err(reason)) => {
            vec![tag_row("[session]", "attached nothing: ", Some(reason))]
        }
        SwitchReport::Theme(Err(reason)) => {
            vec![tag_row("[theme]", "switched nothing: ", Some(reason))]
        }
    };
    rows.into_iter()
        .map(|line| line.styled_line(paint.use_color, &paint.theme))
        .collect()
}

// endregion: --- Functions

// region:    --- Support

/// A report's row: the tag that names what switched, what it became, and the
/// reason it became nothing when it became nothing.
fn tag_row(tag: &str, body: &str, reason: Option<&String>) -> ContentLine {
    let mut spans = vec![
        Span::new(format!("{tag} "), StyleHint::Muted),
        Span::normal(body.to_string()),
    ];
    if let Some(reason) = reason {
        spans.push(Span::new(reason.clone(), StyleHint::Error));
    }
    ContentLine::from_spans(spans)
}

/// The attached session's rows: the transcript it carries.
fn session_rows(attached: &AttachedSession) -> Vec<ContentLine> {
    attached
        .transcript
        .iter()
        .map(|row| ContentLine::single(row.clone(), StyleHint::Normal))
        .collect()
}

// endregion: --- Support
