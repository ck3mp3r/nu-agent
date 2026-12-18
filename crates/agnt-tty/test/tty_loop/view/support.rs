//! The goldens' shared fixtures: a model, a frame's rows, the band's counters, and
//! the ink a block paints in.

use agnt_kernel::Usage;
use agnt_render::footer::CostTotal;
use agnt_runtime::protocol::picker::{ModelPrice, PriceUnit};

use crate::tty_loop::LoopPaint;
use crate::tty_loop::model::LoopModel;
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::paint::display_width;
use crate::tty_loop::picker::PickerPools;
use crate::tty_loop::selector::{ModelRowFacts, SelectorOption};
use crate::tty_loop::status::{LoopStatus, StatsBand};

// region:    --- Fixtures

/// The paint width the goldens use: wide enough to keep one row per line.
pub(super) const WIDE: u16 = 80;

/// The clock reading the picker goldens paint at: one fixed instant, so a session's day
/// head is the same bytes twice.
pub(super) const NOW: u128 = 1_766_000_000_000;

/// A composer model with `text` typed into it.
pub(super) fn composer(text: &str) -> LoopModel {
    let mut model = LoopModel::new(WIDE, PickerPools::default());
    for ch in text.chars() {
        model.update(LoopMsg::Key(LoopKey::Char(ch)));
    }
    model
}

/// A composer model whose draft is `words`, one per logical line.
pub(super) fn multiline(words: &[&str]) -> LoopModel {
    let mut model = LoopModel::new(WIDE, PickerPools::default());
    for (index, word) in words.iter().enumerate() {
        if index > 0 {
            model.update(LoopMsg::Key(LoopKey::AltEnter));
        }
        for ch in word.chars() {
            model.update(LoopMsg::Key(LoopKey::Char(ch)));
        }
    }
    model
}

/// The frame a composer view paints at `columns`: the border rows and the content
/// rows between them.
pub(super) fn framed(columns: usize, rows: &[String]) -> String {
    let rule = "─".repeat(columns - 2);
    let mut block = format!("╭{rule}╮");
    for row in rows {
        block.push_str(&format!("\n│{row}│"));
    }
    block.push_str(&format!("\n╰{rule}╯"));
    block
}

/// One frame content row, padded to the frame's inner width.
pub(super) fn inner(text: &str, columns: usize) -> String {
    format!("{text}{}", " ".repeat(columns - 2 - display_width(text)))
}

// endregion: --- Fixtures

// region:    --- Ink

/// One theme slot as the `r;g;b` run an escape spells it.
pub(super) fn ink_of(color: agnt_render::Color) -> String {
    format!("{};{};{}", color.r, color.g, color.b)
}

/// Every background run a styled row carries, as the `r;g;b` run an escape spells
/// it: the surface a row sits on.
pub(super) fn bands(row: &str) -> Vec<String> {
    let mut runs = Vec::new();
    let mut rest = row;
    while let Some(start) = rest.find("48;2;") {
        let run = &rest[start + "48;2;".len()..];
        let end = run.find('m').unwrap_or(run.len());
        runs.push(run[..end].to_string());
        rest = &run[end..];
    }
    runs
}

/// Every foreground run a styled row carries, in paint order.
pub(super) fn inks(row: &str) -> Vec<String> {
    let mut runs = Vec::new();
    for piece in row.split('\u{1b}').skip(1) {
        let Some(body) = piece.strip_prefix('[') else {
            continue;
        };
        let Some(codes) = body.split('m').next() else {
            continue;
        };
        let Some(rest) = codes.split("38;2;").nth(1) else {
            continue;
        };
        let run: Vec<&str> = rest.split(';').take(3).collect();
        runs.push(run.join(";"));
    }
    runs
}

// endregion: --- Ink

// region:    --- Test Support

/// A session at the footer's fullest: an identity pair, a location, a known window,
/// and one priced call behind it.
pub(super) fn footer_status() -> LoopStatus {
    let mut status = LoopStatus::new("anthropic/x", Some("reviewer".to_string()))
        .with_location(Some("~/proj".to_string()), Some("main".to_string()))
        .with_context_window(Some(10_000));
    status.fold_usage(&usage(Some(1_200), Some(40), Some(0.0124), true));
    status
}

/// A status with no model active and nothing spent: the selector block's plain
/// state.
pub(super) fn idle() -> LoopStatus {
    LoopStatus::default()
}

/// A status running `model`, with `consumed` tokens behind its newest call.
pub(super) fn running(model: &str, consumed: Option<u64>) -> LoopStatus {
    let mut status = LoopStatus::new(model, None);
    if let Some(total) = consumed {
        status.fold_usage(&usage(Some(total), None, None, false));
    }
    status
}

/// The facts one model row draws: its provider block, the window it was resolved
/// with, what it costs, and whether this configuration declares it.
pub(super) fn model_facts(
    identity: &str,
    window: Option<u32>,
    cost: Option<ModelPrice>,
    configured: bool,
) -> ModelRowFacts {
    let provider = identity.split_once('/').map_or(identity, |(head, _)| head);
    ModelRowFacts {
        provider: provider.to_string(),
        title: provider.to_string(),
        context_window: window,
        cost,
        configured,
    }
}

/// A model's price, as the catalog resolved it: three dollars in, fifteen out, per
/// million tokens.
pub(super) fn price() -> Option<ModelPrice> {
    Some(ModelPrice {
        input: 3.0,
        output: 15.0,
        unit: PriceUnit::PerMillionTokens,
    })
}

/// One model row: its identity, the window it was resolved with, and whether this
/// configuration declares it.
pub(super) fn model_option(
    identity: &str,
    window: Option<u32>,
    configured: bool,
) -> SelectorOption {
    SelectorOption::model(
        identity,
        model_facts(identity, window, price(), configured),
        Vec::new(),
    )
}

/// The counters the render-stats band reports, every one of them held.
pub(super) fn stats_band() -> StatsBand {
    StatsBand {
        tokens: Some(1540),
        window: Some(10_000),
        cost: Some(CostTotal {
            total: 0.042,
            lower_bound: false,
        }),
        queued: 2,
        live: 3,
    }
}

/// `text` right-aligned in `width` display columns.
pub(super) fn right_aligned(text: &str, width: usize) -> String {
    format!(
        "{}{text}",
        " ".repeat(width.saturating_sub(display_width(text)))
    )
}

/// The loop's ink as a surface that may not colour: every golden that asserts
/// bytes asserts these.
pub(super) fn paint() -> LoopPaint {
    LoopPaint::default()
}

/// The loop's ink with colours on: the theme the SGR goldens are measured in.
pub(super) fn colored() -> LoopPaint {
    LoopPaint {
        theme: theme(),
        use_color: true,
        ..LoopPaint::default()
    }
}

/// The theme the coloured goldens paint in.
pub(super) fn theme() -> agnt_render::Theme {
    agnt_render::Theme::from(&agnt_render::ThemeName::CatppuccinMocha.resolve())
}

/// One call's totals, as the completion record carries them.
pub(super) fn usage(
    total: Option<u64>,
    reasoning: Option<u64>,
    cost: Option<f64>,
    complete: bool,
) -> Usage {
    Usage {
        input_tokens: 1,
        output_tokens: 1,
        total_tokens: total,
        reasoning_tokens: reasoning,
        cost,
        cost_complete: complete,
    }
}

// endregion: --- Test Support
