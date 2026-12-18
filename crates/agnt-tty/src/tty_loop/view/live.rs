//! The live block's views: the status footer under the composer's place, the render-stats
//! band under it, the transient line above it, and the gate card that answers a permission
//! ask.
//!
//! The selector block is its own view, in [`super::selector`]: its rows are a table
//! where the model pool draws one, and this file draws the rows every other block
//! shares.

use std::borrow::Cow;

use agnt_render::footer::{FooterPart, FooterSegment, cost_label};
use agnt_render::transcript::ir::{ContentLine, Span, StyleHint};

use crate::tty_loop::LoopPaint;
use crate::tty_loop::paint::display_width;
use crate::tty_loop::status::{Deferred, LoopStatus, StatsBand, StatusNote};
use crate::view::TtyView;

use super::frame::view_frame;
use super::support::truncate_width;

// region:    --- Types

/// The gate's decision keys, as the card lists them: the bracketed key a press
/// answers with and the sentence beside it, in the order the loop answers them. The
/// sentences carry the two spaces that separate one key's group from the next, so
/// the row is the TUI's card's row exactly.
const GATE_KEYS: [(&str, &str); 3] = [
    ("[a]", " allow once  "),
    ("[A]", " allow always  "),
    ("[d]", " deny"),
];

/// What an armed quit confirmation says: the words the confirming press is
/// answered with, in the TUI's spelling.
const QUIT_CONFIRM_HINT: &str = "Ctrl-C again to quit";

/// The separator between two band segments: one space, U+00B7 MIDDLE DOT, one space.
/// A dropped leading segment drops its separator with it, so the row never opens on
/// one.
const BAND_SEPARATOR: &str = " · ";

/// The legend that decodes the band's data row: one `<name>: <meaning>` segment per
/// data segment, in the data row's order.
const BAND_LEGEND: [&str; 5] = [
    "tokens: newest call total",
    "window: model context window",
    "cost: session spend",
    "queued: prompts behind the turn",
    "live: entries still growing",
];

// endregion: --- Types

// region:    --- Functions

/// The status footer: the identity pair the session runs as and the usage tail it
/// has spent on the left, the branch it works on and the path it works in on the
/// right.
///
/// Nothing until the mode named the pair: a footer that names nothing would push the
/// frame up for a blank row. The segments, their budgets, their bytes and the row set
/// they fit in are the shared footer model's; this view only places them and names the
/// role each segment wears.
///
/// One row when both ends fit. When they do not, the left end takes the whole width and
/// the right end rides the row under it, right-aligned across the paint width — the
/// spaces before it carry no ink — so no fact of the footer is ever dropped for want of
/// room: the row count is the model's answer, and this view places it.
pub(crate) fn view_status(
    status: &LoopStatus,
    busy_millis: Option<u128>,
    columns: u16,
    paint: &LoopPaint,
) -> Vec<String> {
    let model = status.identity();
    if model.is_empty() {
        return Vec::new();
    }
    let width = usize::from(columns);
    let facts = status.footer(busy_millis, &model);
    let (left, right_end) = facts.rows(width);
    let mut rows = vec![footer_row(left, busy_millis, paint)];
    if let Some(right_end) = right_end {
        rows.push(footer_row(
            right_aligned(right_end, width),
            busy_millis,
            paint,
        ));
    }
    rows
}

/// The render-stats band: the counters the loop holds on the top row, and the
/// legend that decodes them on the row under it.
///
/// The band sits under the status line at the screen's bottom, where the TUI draws
/// it, and never displaces the frame, the status line, or the transcript: every row
/// is one row by construction. Each row is right-aligned in the paint width and
/// drops its own leading segments until what is left fits, and a row whose tail
/// segment cannot fit paints nothing at all.
///
/// The numbers are the loop's and the words are this drawer's: no counter carries a
/// display string, and the legend is derived here from the data row's own order.
pub(crate) fn view_stats_band(band: &StatsBand, columns: u16, paint: &LoopPaint) -> Vec<String> {
    let width = usize::from(columns);
    [band_segments(band), BAND_LEGEND.map(str::to_string)]
        .into_iter()
        .filter_map(|segments| band_row(&segments, width, paint))
        .collect()
}

/// The transient line's row: the cancel confirmation, the stop marker, the answer a
/// press gets when the turn it meant to stop already finished, the note a held-back
/// apply leaves, or a narrated warning.
///
/// The words are this drawer's, and the model carries only the note: a sentence
/// written once here is the sentence every surface that reads the note says. The one
/// note whose words are not the drawer's is a warning: its sentence is the runtime's
/// narration, because the runtime is the end that knows it. The row lands where the TUI
/// draws its status message — above the footer, under the frame — and is cut at the
/// paint width, because a message that wrapped would push the frame up by a line nobody
/// asked for.
pub(crate) fn view_message(note: &StatusNote, columns: u16, paint: &LoopPaint) -> String {
    let (text, hint) = note_parts(note);
    let row = truncate_width(&text, usize::from(columns));
    ContentLine::single(row, hint).styled_line(paint.use_color, &paint.theme)
}

/// The quit confirmation's hint row: a first Ctrl-C draws it where the TUI draws
/// its status message — above the footer, under the frame — and the next paint
/// after the arm clears drops it again.
///
/// `None` while no arm is live: an empty row would push the frame up for nothing.
pub(crate) fn view_quit_hint(armed: bool, columns: u16, paint: &LoopPaint) -> Option<String> {
    if !armed {
        return None;
    }
    let row = truncate_width(QUIT_CONFIRM_HINT, usize::from(columns));
    let line = ContentLine::single(row, StyleHint::Muted);
    Some(line.styled_line(paint.use_color, &paint.theme))
}

/// The gate card: the input frame's own rows with the decision keys inside it.
///
/// The card paints in the composer's place, and its cells are the TUI's card's: the
/// rounded frame over the paint width and ONE inner row of decision keys — the key
/// each press answers with in the running ink, the sentence beside it plain. Nothing
/// of the ask is repeated inside the frame: the call's own row and the producer's
/// preview band are the transcript's, drawn there as the pending tool entry's rows,
/// so the surface that draws the ask's data is the one that owns it.
///
/// The frame wears the same ink the composer's does: the pane draws the ask inside the
/// input box, whose border follows the pane's focus, and the ask is what the keys
/// answer in this mode — so the card is the focused frame, not a quiet one.
pub(crate) fn view_gate(columns: u16, paint: &LoopPaint) -> String {
    let mut spans = Vec::with_capacity(GATE_KEYS.len() * 2);
    for (key, sentence) in GATE_KEYS {
        spans.push(Span::new(key.to_string(), StyleHint::StatusRunning));
        spans.push(Span::normal(sentence.to_string()));
    }
    view_frame(
        vec![ContentLine::from_spans(spans)],
        usize::from(columns),
        StyleHint::Focus,
        paint,
    )
}

// endregion: --- Functions

// region:    --- Support

/// The band's data row: one segment per counter, in the legend's order.
///
/// A counter the loop does not hold says so instead of printing a number no call
/// reported: `unreported` for a token total, `unknown` for a window the model was
/// not resolved with, and `unpriced` for a session nothing priced.
fn band_segments(band: &StatsBand) -> [String; 5] {
    let tokens = band
        .tokens
        .map_or_else(|| "unreported".to_string(), |tokens| tokens.to_string());
    let window = band
        .window
        .map_or_else(|| "unknown".to_string(), |window| window.to_string());
    let cost = band.cost.map_or_else(
        || "unpriced".to_string(),
        |cost| cost_label(cost.total, cost.lower_bound),
    );
    [
        format!("tokens: {tokens}"),
        format!("window: {window}"),
        format!("cost: {cost}"),
        format!("queued: {}", band.queued),
        format!("live: {}", band.live),
    ]
}

/// One band row: the segments joined by the separator and right-aligned in `width`
/// columns, its leading segments dropped until what is left fits.
///
/// `None` when not even the tail segment fits: a row that cut a segment would state
/// a number it does not hold, so the row keeps its background instead.
fn band_row(segments: &[String], width: usize, paint: &LoopPaint) -> Option<String> {
    let mut first = 0;
    while first < segments.len() {
        let text = segments[first..].join(BAND_SEPARATOR);
        let needed = display_width(&text);
        if needed <= width {
            let row = format!("{}{text}", " ".repeat(width - needed));
            let line = ContentLine::single(row, StyleHint::Meta);
            return Some(line.styled_line(paint.use_color, &paint.theme));
        }
        first += 1;
    }
    None
}

/// What a note says, and the ink it says it in.
///
/// The words are the runtime's for the deferral and the surface's for the rest, spelled
/// once for this surface: the arm invites the press that confirms it, the lost arm
/// reports what it found, the stop marker states what the cancel asked for, and a
/// held-back apply names what waits. The three deferral sentences are the orchestrator's
/// own, so the two surfaces that can state a wait state the same one. The stop marker
/// wears the notice lane's ink — it reports a fact about a turn, where the others report
/// a key or a command waiting — and a warning wears the failure ink, which is where the
/// TUI paints the same narration.
fn note_parts(note: &StatusNote) -> (Cow<'_, str>, StyleHint) {
    match note {
        StatusNote::CancelArmed => (Cow::Borrowed("Esc again to cancel"), StyleHint::Muted),
        StatusNote::TurnFinished => (
            Cow::Borrowed("turn already finished — nothing to cancel"),
            StyleHint::Muted,
        ),
        StatusNote::Deferred(deferred) => (
            Cow::Borrowed(deferred_sentence(*deferred)),
            StyleHint::Muted,
        ),
        StatusNote::Warning(text) => (Cow::Borrowed(text.as_str()), StyleHint::Error),
        StatusNote::TurnStopped => (Cow::Borrowed("Turn stopped"), StyleHint::RoleNotice),
    }
}

/// What the status line says about a held-back apply.
///
/// The three sentences are the orchestrator's own — the surface a prompt sent through the
/// worker is drawn on states them there — so the two surfaces that can report a wait
/// report the same one.
fn deferred_sentence(deferred: Deferred) -> &'static str {
    match deferred {
        Deferred::New => "/new applies after the current turn finishes",
        Deferred::Model => "model switch applies after the current turn finishes",
        Deferred::Agent => "agent switch applies after the current turn finishes",
    }
}

/// One footer row: the segments painted in the role each one names.
fn footer_row(
    segments: Vec<FooterSegment>,
    busy_millis: Option<u128>,
    paint: &LoopPaint,
) -> String {
    let busy = busy_millis.is_some();
    let spans = segments
        .into_iter()
        .map(|segment| Span::new(segment.text, footer_hint(segment.part, busy)))
        .collect();
    ContentLine::from_spans(spans).styled_line(paint.use_color, &paint.theme)
}

/// `segments` placed at the row's right edge: the padding before them is a gap segment,
/// which paints no ink of its own.
fn right_aligned(segments: Vec<FooterSegment>, width: usize) -> Vec<FooterSegment> {
    let taken: usize = segments
        .iter()
        .map(|segment| display_width(&segment.text))
        .sum();
    let mut row = Vec::with_capacity(segments.len() + 1);
    row.push(FooterSegment {
        part: FooterPart::Gap,
        text: " ".repeat(width.saturating_sub(taken)),
    });
    row.extend(segments);
    row
}

/// The hint a footer segment's role names on this surface.
fn footer_hint(part: FooterPart, busy: bool) -> StyleHint {
    match part {
        FooterPart::Indicator if busy => StyleHint::StatusRunning,
        FooterPart::Indicator => StyleHint::Success,
        FooterPart::Agent => StyleHint::RoleAssistant,
        FooterPart::Separator => StyleHint::RoleSeparator,
        FooterPart::Model | FooterPart::Usage | FooterPart::Cwd | FooterPart::Gap => {
            StyleHint::Muted
        }
        FooterPart::Branch => StyleHint::Focus,
    }
}

// endregion: --- Support
