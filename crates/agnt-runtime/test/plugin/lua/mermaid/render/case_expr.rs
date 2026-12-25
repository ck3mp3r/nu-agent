//! The expression text a Nushell case writes, resolved to the value the case
//! reads: a quoted text, a bound name, a width, a list of sources, or the card a
//! `(render <source> <width>)` call draws. Only the forms the plugin's own suite
//! uses are read: a sum of terms, a `render` call, and the `lines`, `first`,
//! `last`, `str replace` and `get` stages. Any other form answers no value, and
//! the assertion that reads it pins nothing.

use std::collections::HashMap;

// region:    --- Types

/// The value a Nushell expression resolves to: a text, a width, a list, or a card
/// the Lua twin still has to draw.
#[derive(Clone)]
pub(super) enum Value {
    Text(String),
    Number(u16),
    List(Vec<Value>),
    Card {
        source: String,
        width: u16,
        select: Select,
    },
}

/// The part of a card an expression reads: all of it, its lines, or one line.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Select {
    Whole,
    Lines,
    First,
    Last,
}

// endregion: --- Types

// region:    --- Fixtures

/// The value of a term: a quoted text, a bound name, a number, or the expression a
/// parenthesis wraps.
pub(super) fn resolve(term: &str, env: &HashMap<String, Value>) -> Option<Value> {
    let term = term.trim();
    if term.starts_with("$\"") {
        return interpolated(term, env).map(Value::Text);
    }
    if term.starts_with('(') && term_len(term) == Some(term.len()) {
        return resolve_expr(&term[1..term.len() - 1], env);
    }
    if let Some(text) = nu_literal(term) {
        return Some(Value::Text(text));
    }
    if let Some(held) = term.strip_prefix('$') {
        return match held.split_once('.') {
            Some((name, field)) => match env.get(name)? {
                Value::List(items) => items.get(field.parse::<usize>().ok()?).cloned(),
                _ => None,
            },
            None => env.get(held).cloned(),
        };
    }
    term.parse::<u16>().ok().map(Value::Number)
}

/// The value of a sum of terms: the texts it joins, or the one term it holds.
pub(super) fn resolve_sum(text: &str, env: &HashMap<String, Value>) -> Option<Value> {
    let parts = split_top(text, " + ");
    if parts.len() == 1 {
        return resolve(&parts[0], env);
    }
    let mut joined = String::new();
    for part in &parts {
        match resolve(part, env)? {
            Value::Text(text) => joined.push_str(&text),
            _ => return None,
        }
    }
    Some(Value::Text(joined))
}

/// The two terms an assertion line carries: the first term's own source text and
/// the rest of the line.
pub(super) fn split_terms(text: &str) -> Option<(&str, &str)> {
    let text = text.trim_start();
    let len = term_len(text)?;
    Some((&text[..len], text[len..].trim()))
}

/// The quoted string literals of `text`, in order, their escapes decoded.
pub(super) fn literals_in(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('"') {
        let tail = &rest[at..];
        let Some(len) = term_len(tail) else {
            break;
        };
        if let Some(text) = nu_literal(&tail[..len]) {
            found.push(text);
        }
        rest = &tail[len..];
    }
    found
}

// endregion: --- Fixtures

// region:    --- Support

/// The value of one expression inside a parenthesis: a `render` call, or a sum of
/// terms, then the pipeline stages it feeds.
fn resolve_expr(inner: &str, env: &HashMap<String, Value>) -> Option<Value> {
    let segments = split_top(inner, "|");
    let head = segments[0].trim();
    let mut value = match head.strip_prefix("render ") {
        Some(rest) => {
            let (source, width) = split_terms(rest)?;
            let source = match resolve(source, env)? {
                Value::Text(text) => text,
                _ => return None,
            };
            let width = match resolve(width, env)? {
                Value::Number(number) => number,
                _ => return None,
            };
            Value::Card {
                source,
                width,
                select: Select::Whole,
            }
        }
        None => resolve_sum(head, env)?,
    };
    for stage in &segments[1..] {
        value = stage_of(value, stage.trim())?;
    }
    Some(value)
}

/// The value one pipeline stage leaves: the lines of a card, one of them, a text
/// with a run replaced, or one element of a list.
fn stage_of(value: Value, stage: &str) -> Option<Value> {
    match stage {
        "lines" => match value {
            Value::Card {
                source,
                width,
                select: Select::Whole,
            } => Some(Value::Card {
                source,
                width,
                select: Select::Lines,
            }),
            _ => None,
        },
        "first" => match value {
            Value::Card {
                source,
                width,
                select: Select::Lines,
            } => Some(Value::Card {
                source,
                width,
                select: Select::First,
            }),
            _ => None,
        },
        "last" => match value {
            Value::Card {
                source,
                width,
                select: Select::Lines,
            } => Some(Value::Card {
                source,
                width,
                select: Select::Last,
            }),
            _ => None,
        },
        _ if stage.starts_with("str replace") => {
            let args = literals_in(stage);
            if args.len() != 2 {
                return None;
            }
            match value {
                Value::Text(text) => Some(Value::Text(text.replace(&args[0], &args[1]))),
                _ => None,
            }
        }
        _ if stage.starts_with("get ") => {
            let at = stage[4..].trim().parse::<usize>().ok()?;
            match value {
                Value::List(items) => items.get(at).cloned(),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The length of the first term of `text`: a quoted string, a parenthesised
/// expression, a bound name, or a bare word.
fn term_len(text: &str) -> Option<usize> {
    match text.chars().next()? {
        '"' => {
            let mut escaped = false;
            for (index, ch) in text.char_indices().skip(1) {
                match ch {
                    _ if escaped => escaped = false,
                    '\\' => escaped = true,
                    '"' => return Some(index + 1),
                    _ => {}
                }
            }
            None
        }
        '(' => {
            let mut depth = 0usize;
            let mut quoted = false;
            let mut escaped = false;
            for (index, ch) in text.char_indices() {
                if quoted {
                    match ch {
                        _ if escaped => escaped = false,
                        '\\' => escaped = true,
                        '"' => quoted = false,
                        _ => {}
                    }
                    continue;
                }
                match ch {
                    '"' => quoted = true,
                    '(' => depth += 1,
                    ')' => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            return Some(index + 1);
                        }
                    }
                    _ => {}
                }
            }
            None
        }
        '$' if text.starts_with("$\"") => {
            let mut depth = 0usize;
            let mut escaped = false;
            for (index, ch) in text.char_indices().skip(2) {
                if escaped {
                    escaped = false;
                    continue;
                }
                match ch {
                    '\\' => escaped = true,
                    '"' if depth == 0 => return Some(index + 1),
                    '(' => depth += 1,
                    ')' => depth = depth.saturating_sub(1),
                    _ => {}
                }
            }
            None
        }
        '$' => Some(
            text[1..]
                .find(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
                .map_or(text.len(), |at| at + 1),
        ),
        _ => Some(text.find(char::is_whitespace).unwrap_or(text.len())),
    }
}

/// The pieces of `text` around `sep`, split only where no parenthesis and no
/// quoted string is open.
fn split_top(text: &str, sep: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut quoted = false;
    let mut escaped = false;
    let mut start = 0usize;
    for (index, ch) in text.char_indices() {
        if index < start {
            continue;
        }
        if quoted {
            match ch {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => quoted = false,
                _ => {}
            }
            continue;
        }
        match ch {
            '"' => quoted = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ if depth == 0 && text[index..].starts_with(sep) => {
                parts.push(text[start..index].to_string());
                start = index + sep.len();
            }
            _ => {}
        }
    }
    parts.push(text[start..].to_string());
    parts
}

/// The text of a `$"..."` interpolated string: its escapes decoded, and every
/// parenthesised expression inside it replaced by the text it resolves to.
fn interpolated(text: &str, env: &HashMap<String, Value>) -> Option<String> {
    let mut out = String::new();
    let mut at = 2usize;
    while at < text.len() {
        let ch = text[at..].chars().next()?;
        match ch {
            '\\' => {
                at += 1;
                let next = text[at..].chars().next()?;
                out.push(match next {
                    'n' => '\n',
                    't' => '\t',
                    other => other,
                });
                at += next.len_utf8();
            }
            '"' => return Some(out),
            '(' => {
                let len = term_len(&text[at..])?;
                match resolve_expr(&text[at + 1..at + len - 1], env)? {
                    Value::Text(part) => out.push_str(&part),
                    _ => return None,
                }
                at += len;
            }
            other => {
                out.push(other);
                at += other.len_utf8();
            }
        }
    }
    None
}

/// The text of the double-quoted Nushell literal `text` starts with, its escapes
/// decoded.
fn nu_literal(text: &str) -> Option<String> {
    if !text.starts_with('"') {
        return None;
    }
    let len = term_len(text)?;
    if len < 2 || !text[..len].ends_with('"') {
        return None;
    }
    let mut decoded = String::new();
    let mut characters = text[1..len - 1].chars();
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

// endregion: --- Support
