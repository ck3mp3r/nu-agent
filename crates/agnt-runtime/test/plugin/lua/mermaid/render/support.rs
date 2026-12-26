//! The golden seed cases: the Nushell suite under `plugins/nu/mermaid/test/render/`
//! is the spec of record, and every case read here is one of its `render $source
//! <width>` cases, drawn by the Lua twin at the same width and compared with the
//! card Nushell pinned.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::path::{Path, PathBuf};

use serde_json::json;

use crate::plugin::engine::EvalClass;
use crate::plugin::lua::LuaEngine;

use super::super::super::support::Result;
use super::super::fixtures::mermaid_engine;

// region:    --- Types

/// One case the Nushell suite pins: the source, the width the card is drawn at,
/// and the card the suite expects.
pub(super) struct Case {
    pub(super) name: String,
    pub(super) source: String,
    pub(super) width: u16,
    pub(super) expected: String,
}

// endregion: --- Types

// region:    --- Fixtures

/// The render cases one Nushell case file pins, in the order it writes them. A
/// case whose block does not carry the plain `source`/`expected`/`render` shape
/// is skipped: the suite pins those cards through its own helpers.
pub(super) fn cases_of(file: &str) -> Result<Vec<Case>> {
    let text = std::fs::read_to_string(nu_case_file(file))?;
    Ok(blocks_of(&text)
        .into_iter()
        .filter_map(|(name, block)| case_of(&name, &block))
        .collect())
}

/// The card the Lua twin draws for `case` at the case's own width, through the
/// preview the host shows before the gate.
pub(super) async fn card_of(
    engines: &mut HashMap<u16, LuaEngine>,
    cwd: &Path,
    case: &Case,
) -> Result<String> {
    let engine = match engines.entry(case.width) {
        Entry::Occupied(held) => held.into_mut(),
        Entry::Vacant(slot) => slot.insert(mermaid_engine(cwd, case.width)?),
    };
    let answer = engine
        .eval_command(
            "render_mermaid_preview",
            json!({ "content": case.source }),
            EvalClass::Tool,
        )
        .await?;
    let card = answer
        .as_str()
        .ok_or_else(|| format!("the preview must answer a card, got {answer}"))?;
    Ok(card.to_string())
}

/// The preview the Lua twin draws for `source` at `width`: the card the host shows
/// before the gate, for a case no `Case` record carries.
pub(super) async fn preview_of(
    engines: &mut HashMap<u16, LuaEngine>,
    cwd: &Path,
    width: u16,
    source: &str,
) -> Result<String> {
    let engine = match engines.entry(width) {
        Entry::Occupied(held) => held.into_mut(),
        Entry::Vacant(slot) => slot.insert(mermaid_engine(cwd, width)?),
    };
    let answer = engine
        .eval_command(
            "render_mermaid_preview",
            json!({ "content": source }),
            EvalClass::Tool,
        )
        .await?;
    let card = answer
        .as_str()
        .ok_or_else(|| format!("the preview must answer a card, got {answer}"))?;
    Ok(card.to_string())
}

/// The first card `name` pins in the Nushell case file: the source the case's
/// first `(render $<source> <width>)` draws, and the card the `let` after that
/// source names. A case that pins several cards — a block whose second half
/// draws a second block, a label the case writes twice — answers its first one
/// here, where `cases_of` skips it whole.
pub(super) fn first_case_of(file: &str, name: &str) -> Result<Case> {
    let text = std::fs::read_to_string(nu_case_file(file))?;
    let (held, block) = blocks_of(&text)
        .into_iter()
        .find(|(held, _)| held == name)
        .ok_or_else(|| format!("the Nushell case file `{file}` pins no `{name}` case"))?;
    Ok(case_of_first(&held, &block)
        .ok_or_else(|| format!("the case `{name}` pins no source/expected card pair"))?)
}

/// The Nushell case file under the shipped plugin's suite.
pub(super) fn nu_case_file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins/nu/mermaid/test/render")
        .join(name)
}

// endregion: --- Fixtures

// region:    --- Test Support

/// Assert the Lua card equals the card Nushell pinned for `case`, naming the case
/// and the first cell they differ at rather than printing both whole.
pub(super) fn assert_case(card: &str, case: &Case) {
    if card == case.expected {
        return;
    }
    let at = card
        .chars()
        .zip(case.expected.chars())
        .position(|(left, right)| left != right)
        .unwrap_or_else(|| card.chars().count().min(case.expected.chars().count()));
    let window =
        |text: &str| -> String { text.chars().skip(at.saturating_sub(30)).take(60).collect() };
    panic!(
        "case `{}` at width {}: the cards differ from cell {at}: lua `{}`, nushell `{}`",
        case.name,
        case.width,
        window(card),
        window(&case.expected)
    );
}

/// The `def test_<name> [] { ... }` blocks of a Nushell file, braces to braces,
/// each with the case's name.
pub(super) fn blocks_of(text: &str) -> Vec<(String, String)> {
    let mut blocks = Vec::new();
    let mut held: Option<(String, String)> = None;
    for line in text.lines() {
        if line.starts_with("def test_") && line.ends_with("[] {") {
            let name = line["def ".len()..line.len() - " [] {".len()].to_string();
            held = Some((name, String::new()));
            continue;
        }
        if let Some((_, block)) = held.as_mut() {
            if line == "}" {
                if let Some(done) = held.take() {
                    blocks.push(done);
                }
            } else {
                block.push_str(line);
                block.push('\n');
            }
        }
    }
    blocks
}

/// One block read as a case: a `source`, an `expected` and exactly one
/// `(render $source <width>)`. A block that carries anything else answers none.
pub(super) fn case_of(name: &str, block: &str) -> Option<Case> {
    let source = nu_string(block, "let source = ")?;
    let expected = nu_string(block, "let expected = ")?;
    let mut widths = Vec::new();
    for (index, _) in block.match_indices("(render ") {
        let tail = &block[index + "(render ".len()..];
        let end = tail.find(')')?;
        let call = &tail[..end];
        let width = call.strip_prefix("$source ")?.trim().parse::<u16>().ok()?;
        widths.push(width);
    }
    if widths.len() != 1 {
        return None;
    }
    Some(Case {
        name: name.to_string(),
        source,
        width: widths[0],
        expected,
    })
}

/// The first source/expected card pair of a case block: the source the block's
/// first `(render $<source> <width>)` draws, the width it names, and the card the
/// block pins for it — the `let expected` the source is drawn against, or the
/// `let` right after the source where the case names its card by another name.
fn case_of_first(name: &str, block: &str) -> Option<Case> {
    let at = block.find("(render $")?;
    let call = &block[at + "(render $".len()..];
    let var = call.split_whitespace().next()?;
    let width = call[var.len()..]
        .trim_start()
        .split(')')
        .next()?
        .trim()
        .parse::<u16>()
        .ok()?;
    let anchor = format!("let {var} = ");
    let start = block[..at].rfind(&anchor)?;
    let source = nu_string(&block[start..at], &anchor)?;
    let expected = nu_string(&block[start..at], "let expected = ").or_else(|| {
        let tail = &block[start..];
        let after = &tail[tail.find('\n')?..];
        let next = after.find("let ")?;
        let expected_name = after[next + "let ".len()..].split([' ', '=']).next()?;
        nu_string(&after[next..], &format!("let {expected_name} = "))
    })?;
    Some(Case {
        name: name.to_string(),
        source,
        width,
        expected,
    })
}

/// The double-quoted Nushell literal after `anchor`, its `\n` and `\"` escapes
/// decoded.
fn nu_string(block: &str, anchor: &str) -> Option<String> {
    let start = block.find(anchor)? + anchor.len();
    let rest = &block[start..];
    let line = rest.strip_prefix('"')?.lines().next()?;
    let end = line.rfind('"')?;
    let mut decoded = String::new();
    let mut characters = line[..end].chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            decoded.push(character);
            continue;
        }
        match characters.next()? {
            'n' => decoded.push('\n'),
            't' => decoded.push('\t'),
            other => decoded.push(other),
        }
    }
    Some(decoded)
}

// endregion: --- Test Support
