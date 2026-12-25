//! The pinned cards of the Nushell blocks the plain case reader skips: a block that
//! draws more than one card, names its source inline, or loops over a list of
//! sources. Every `assert equal (render <source> <width>) <card>` the block writes,
//! every comparison of two cards, and every `assert_card_fits` becomes one `Pin`,
//! resolved the way the Nushell case resolves it. A block may contribute fewer
//! pins than it writes: an assertion over a Nushell helper the twin does not
//! expose answers no pin, and the sweep ledger names the block that pins nothing.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::plugin::lua::LuaEngine;

use super::super::super::support::Result;
use super::case_expr::{Select, Value, literals_in, resolve, resolve_sum, split_terms};
use super::support::{blocks_of, case_of, nu_case_file, preview_of};

// region:    --- Types

/// One assertion a Nushell case pins: the source, the width the card is drawn at,
/// and what the case expects of that card.
pub(super) struct Pin {
    pub(super) name: String,
    pub(super) source: String,
    pub(super) width: u16,
    pub(super) expect: Expect,
}

/// What a Nushell case expects of the card a `(render ...)` call draws.
pub(super) enum Expect {
    /// The whole card, as text.
    Card(String),
    /// The card's first line alone.
    FirstLine(String),
    /// The card's last line alone.
    LastLine(String),
    /// Only that no line draws past the card's width.
    Fits,
    /// The card another source draws at another width.
    Same { source: String, width: u16 },
}

// endregion: --- Types

// region:    --- Fixtures

/// The pins of every block in `file` the plain case reader skips, in the order the
/// file writes them.
pub(super) fn pins_of(file: &str) -> Result<Vec<Pin>> {
    let text = std::fs::read_to_string(nu_case_file(file))?;
    let mut pins = Vec::new();
    for (name, block) in blocks_of(&text) {
        if case_of(&name, &block).is_some() {
            continue;
        }
        pins.extend(pins_in_block(&name, &block));
    }
    Ok(pins)
}

/// The blocks of `file` that pin a card and that neither the plain case reader nor
/// the pin reader reads: the sweep ledger names each one and says why it stays
/// unpinned.
pub(super) fn unseeded_blocks(file: &str) -> Result<Vec<String>> {
    let text = std::fs::read_to_string(nu_case_file(file))?;
    let mut names = Vec::new();
    for (name, block) in blocks_of(&text) {
        if !block.contains("(render ") && !block.contains("assert_card_fits") {
            continue;
        }
        if case_of(&name, &block).is_some() {
            continue;
        }
        if pins_in_block(&name, &block).is_empty() {
            names.push(name);
        }
    }
    Ok(names)
}

/// Every Nushell case file of the shipped plugin's suite, in name order.
pub(super) fn nu_case_files() -> Result<Vec<String>> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(suite_dir())? {
        let name = entry?.file_name().to_string_lossy().to_string();
        if name.ends_with(".nu") {
            files.push(name);
        }
    }
    files.sort();
    Ok(files)
}

/// The directory the shipped plugin's own suite lives in.
fn suite_dir() -> PathBuf {
    nu_case_file("render.nu")
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default()
}

// endregion: --- Fixtures

// region:    --- Test Support

/// Draw every pin `file` carries with the Lua twin and check it against the card
/// the Nushell case pins, answering how many pins the file holds.
pub(super) async fn assert_pins(
    engines: &mut HashMap<u16, LuaEngine>,
    cwd: &Path,
    file: &str,
) -> Result<usize> {
    let pins = pins_of(file)?;
    for pin in &pins {
        let card = preview_of(engines, cwd, pin.width, &pin.source).await?;
        match &pin.expect {
            Expect::Card(expected) => assert_card(&pin.name, &card, expected),
            Expect::FirstLine(expected) => assert!(
                card.lines().next() == Some(expected.as_str()),
                "case `{}` at width {}: the first line reads `{:?}`, nushell pins `{expected}`",
                pin.name,
                pin.width,
                card.lines().next()
            ),
            Expect::LastLine(expected) => assert!(
                card.lines().last() == Some(expected.as_str()),
                "case `{}` at width {}: the last line reads `{:?}`, nushell pins `{expected}`",
                pin.name,
                pin.width,
                card.lines().last()
            ),
            Expect::Fits => {
                for line in card.lines() {
                    assert!(
                        line.chars().count() <= pin.width as usize,
                        "case `{}`: the line `{line}` draws past the width {}",
                        pin.name,
                        pin.width
                    );
                }
            }
            Expect::Same { source, width } => {
                let other = preview_of(engines, cwd, *width, source).await?;
                assert_card(&pin.name, &card, &other);
            }
        }
    }
    Ok(pins.len())
}

/// Assert the Lua card equals the card the Nushell case pins, naming the case and
/// the first cell they differ at rather than printing both whole.
pub(super) fn assert_card(name: &str, card: &str, expected: &str) {
    if card == expected {
        return;
    }
    let at = card
        .chars()
        .zip(expected.chars())
        .position(|(left, right)| left != right)
        .unwrap_or_else(|| card.chars().count().min(expected.chars().count()));
    let window =
        |text: &str| -> String { text.chars().skip(at.saturating_sub(30)).take(60).collect() };
    panic!(
        "the pin `{name}`: the cards differ from cell {at}: lua `{}`, nushell `{}`",
        window(card),
        window(expected)
    );
}

// endregion: --- Test Support

// region:    --- Support

/// The pins one case block carries, its `let` bindings and its `for` loops
/// resolved the way the Nushell case resolves them.
fn pins_in_block(name: &str, block: &str) -> Vec<Pin> {
    let mut env = HashMap::new();
    let mut pins = Vec::new();
    let lines: Vec<&str> = block.lines().collect();
    walk(&lines, name, &mut env, &mut pins);
    dedupe(pins)
}

/// Drop the `Fits` pins a block writes for a card it already pins whole.
fn dedupe(pins: Vec<Pin>) -> Vec<Pin> {
    let mut held: Vec<Pin> = Vec::new();
    for pin in pins {
        let named = matches!(pin.expect, Expect::Fits);
        let seen = held
            .iter()
            .any(|held| held.source == pin.source && held.width == pin.width);
        if named && seen {
            continue;
        }
        held.push(pin);
    }
    held
}

/// Walk the lines of a block or of a `for` body, binding each `let` it reads and
/// collecting the pins its assertions write.
fn walk(lines: &[&str], name: &str, env: &mut HashMap<String, Value>, pins: &mut Vec<Pin>) {
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index].trim();
        index += 1;
        let Some(rest) = line.strip_prefix("let ") else {
            if let Some(rest) = line.strip_prefix("assert equal ") {
                pin_equal(name, rest, env, pins);
            } else if let Some(rest) = line.strip_prefix("assert_card_fits ") {
                pin_fits(name, rest, env, pins);
            } else if let Some(rest) = line.strip_prefix("for ") {
                index += loop_body(rest, &lines[index..], name, env, pins);
            }
            continue;
        };
        let Some((binding, value)) = rest.split_once(" = ") else {
            continue;
        };
        if value.trim() == "[" {
            let mut body = Vec::new();
            while index < lines.len() {
                let entry = lines[index].trim();
                index += 1;
                if entry == "]" {
                    break;
                }
                if !entry.is_empty() {
                    body.push(entry);
                }
            }
            if let Some(list) = list_of(&body) {
                env.insert(binding.to_string(), list);
            }
            continue;
        }
        if let Some(list) = inline_list(value.trim()) {
            env.insert(binding.to_string(), Value::List(list));
            continue;
        }
        if let Some(resolved) = resolve_sum(value.trim(), env) {
            env.insert(binding.to_string(), resolved);
        }
    }
}

/// Run one `for` body once per element of its list, with the loop variable bound,
/// answering how many lines the body spans.
fn loop_body(
    header: &str,
    rest: &[&str],
    name: &str,
    env: &HashMap<String, Value>,
    pins: &mut Vec<Pin>,
) -> usize {
    let Some((binding, list)) = header.split_once(" in ") else {
        return 0;
    };
    let binding = binding.trim();
    let list = list.trim().trim_end_matches('{').trim();
    let (elements, opened) = match list.strip_prefix('$') {
        Some(held) => match env.get(held) {
            Some(Value::List(elements)) => (elements.clone(), 0),
            _ => return 0,
        },
        None if list == "[" => {
            let mut body = Vec::new();
            let mut at = 0;
            while at < rest.len() {
                let entry = rest[at].trim();
                at += 1;
                if entry == "]" || entry == "] {" {
                    break;
                }
                if !entry.is_empty() {
                    body.push(entry);
                }
            }
            match list_of(&body) {
                Some(Value::List(elements)) => (elements, at),
                _ => return 0,
            }
        }
        None => match inline_list(list) {
            Some(elements) => (elements, 0),
            None => return 0,
        },
    };
    let span = rest[opened..]
        .iter()
        .position(|line| line.trim() == "}")
        .unwrap_or(rest.len() - opened);
    let body: Vec<&str> = rest[opened..opened + span].to_vec();
    for element in elements {
        let mut scoped = env.clone();
        scoped.insert(binding.to_string(), element);
        walk(&body, name, &mut scoped, pins);
    }
    opened + span + usize::from(opened + span < rest.len())
}

/// The pin one `assert equal <lhs> <rhs>` line writes, where either side is a card.
fn pin_equal(name: &str, rest: &str, env: &HashMap<String, Value>, pins: &mut Vec<Pin>) {
    let Some((left, right)) = split_terms(rest) else {
        return;
    };
    let (Some(left), Some(right)) = (resolve(left, env), resolve(right, env)) else {
        return;
    };
    match (left, right) {
        (
            Value::Card {
                source,
                width,
                select,
            },
            Value::Text(text),
        ) => {
            let expect = match select {
                Select::Whole => Expect::Card(text),
                Select::First => Expect::FirstLine(text),
                Select::Last => Expect::LastLine(text),
                Select::Lines => return,
            };
            pins.push(Pin {
                name: name.to_string(),
                source,
                width,
                expect,
            });
        }
        (
            Value::Card {
                source,
                width,
                select: Select::Whole,
            },
            Value::Card {
                source: other,
                width: other_width,
                select: Select::Whole,
            },
        ) => pins.push(Pin {
            name: name.to_string(),
            source,
            width,
            expect: Expect::Same {
                source: other,
                width: other_width,
            },
        }),
        _ => {}
    }
}

/// The pin one `assert_card_fits <term> <width>` line writes.
fn pin_fits(name: &str, rest: &str, env: &HashMap<String, Value>, pins: &mut Vec<Pin>) {
    let Some((term, _)) = split_terms(rest) else {
        return;
    };
    let Some(Value::Card {
        source,
        width,
        select: Select::Whole,
    }) = resolve(term, env)
    else {
        return;
    };
    pins.push(Pin {
        name: name.to_string(),
        source,
        width,
        expect: Expect::Fits,
    });
}

/// The list the lines of a `let <name> = [ ... ]` body spell: a row of quoted
/// strings is one nested list, a line of quoted strings one element per string.
fn list_of(body: &[&str]) -> Option<Value> {
    let mut items = Vec::new();
    for line in body {
        if let Some(inner) = line.strip_prefix('[').and_then(|it| it.strip_suffix(']')) {
            let row: Vec<Value> = literals_in(inner).into_iter().map(Value::Text).collect();
            if row.is_empty() {
                return None;
            }
            items.push(Value::List(row));
            continue;
        }
        for text in literals_in(line) {
            items.push(Value::Text(text));
        }
    }
    if items.is_empty() {
        return None;
    }
    Some(Value::List(items))
}

/// The list an inline `[ ... ]` expression spells: rows of quoted strings, quoted
/// strings, bare words, or the numbers of a range.
fn inline_list(text: &str) -> Option<Vec<Value>> {
    if let Some((from, to)) = text.split_once("..") {
        let from = from.parse::<u16>().ok()?;
        let to = to.parse::<u16>().ok()?;
        return Some((from..to).map(Value::Number).collect());
    }
    if !text.starts_with('[') || !text.ends_with(']') {
        return None;
    }
    let inner = &text[1..text.len() - 1];
    if inner.starts_with('[') {
        let mut rows = Vec::new();
        let mut rest = inner;
        while let Some(at) = rest.find('[') {
            let tail = &rest[at..];
            let end = tail[1..].find(']')? + 1;
            let row: Vec<Value> = literals_in(&tail[1..end])
                .into_iter()
                .map(Value::Text)
                .collect();
            if row.is_empty() {
                return None;
            }
            rows.push(Value::List(row));
            rest = &tail[end + 1..];
        }
        return Some(rows);
    }
    if inner.contains('"') {
        return Some(literals_in(inner).into_iter().map(Value::Text).collect());
    }
    let mut items = Vec::new();
    for word in inner.split_whitespace() {
        items.push(match word.parse::<u16>() {
            Ok(number) => Value::Number(number),
            Err(_) => Value::Text(word.to_string()),
        });
    }
    Some(items)
}

// endregion: --- Support
