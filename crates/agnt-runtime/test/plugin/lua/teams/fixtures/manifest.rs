//! The manifest the Nushell twin declares, read from the twin's own text.

use serde_json::Value;

use super::super::super::support::Result;
use super::paths::nu_script;

// region:    --- Fixtures

/// The manifest the twin `mod.nu` declares, read from the script itself:
/// the record literal the `plugin_manifest` function returns, parsed as JSON.
///
/// The reader understands the literal subset the Nushell record is written in —
/// records, lists, quoted strings and barewords — so the expected record is the
/// twin's own text and never a second copy of it.
pub(crate) fn nushell_manifest() -> Result<Value> {
    let text = std::fs::read_to_string(nu_script())?;
    let header = "def plugin_manifest [] {";
    let start = text
        .find(header)
        .ok_or("the Nushell script must declare `plugin_manifest`")?
        + header.len();
    let open = text[start..]
        .find('{')
        .ok_or("the Nushell `plugin_manifest` must return one record")?
        + start;
    NuLiteral {
        text: &text,
        at: open,
    }
    .value()
}

// endregion: --- Fixtures

// region:    --- NuLiteral

/// One reader over a Nushell record literal.
struct NuLiteral<'a> {
    text: &'a str,
    at: usize,
}

impl NuLiteral<'_> {
    /// One value at the cursor: a record, a list, a string or a bareword.
    fn value(&mut self) -> Result<Value> {
        self.skip_space();
        match self.peek() {
            Some('{') => self.record(),
            Some('[') => self.list(),
            Some('"') => Ok(Value::String(self.string()?)),
            Some(_) => self.bare(),
            None => Err("the Nushell record ends early".into()),
        }
    }

    /// One record: `{ key: value ... }`, closed by `}`.
    fn record(&mut self) -> Result<Value> {
        if self.bump()? != '{' {
            return Err("a Nushell record opens with `{`".into());
        }
        let mut map = serde_json::Map::new();
        loop {
            self.skip_space();
            if self.peek() == Some('}') {
                self.at += 1;
                break;
            }
            let key = self.key()?;
            self.skip_space();
            if self.bump()? != ':' {
                return Err(format!("the field `{key}` needs `:`").into());
            }
            let value = self.value()?;
            map.insert(key, value);
        }
        Ok(Value::Object(map))
    }

    /// One record field's name: the word before `:`.
    fn key(&mut self) -> Result<String> {
        let start = self.at;
        while let Some(ch) = self.peek() {
            if ch == ':' || ch.is_whitespace() {
                break;
            }
            self.bump()?;
        }
        if self.at == start {
            return Err("a Nushell record field needs a name".into());
        }
        Ok(self.text[start..self.at].to_string())
    }

    /// One list: `[ value ... ]`, closed by `]`.
    fn list(&mut self) -> Result<Value> {
        if self.bump()? != '[' {
            return Err("a Nushell list opens with `[`".into());
        }
        let mut items = Vec::new();
        loop {
            self.skip_space();
            if self.peek() == Some(']') {
                self.at += 1;
                break;
            }
            items.push(self.value()?);
        }
        Ok(Value::Array(items))
    }

    /// One double-quoted string, with `\"` and `\\` decoded.
    fn string(&mut self) -> Result<String> {
        if self.bump()? != '"' {
            return Err("a Nushell string opens with `\"`".into());
        }
        let mut out = String::new();
        loop {
            match self.bump()? {
                '"' => break,
                '\\' => out.push(self.bump()?),
                other => out.push(other),
            }
        }
        Ok(out)
    }

    /// One bareword: `true`, `false`, `null` or an integer.
    fn bare(&mut self) -> Result<Value> {
        let start = self.at;
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() || matches!(ch, '}' | ']' | '{' | '[' | ',') {
                break;
            }
            self.bump()?;
        }
        let word = &self.text[start..self.at];
        match word {
            "true" => Ok(Value::Bool(true)),
            "false" => Ok(Value::Bool(false)),
            "null" => Ok(Value::Null),
            other => other
                .parse::<i64>()
                .map(Value::from)
                .map_err(|_| format!("the bare word `{other}` is not a manifest value").into()),
        }
    }

    /// The next character at the cursor.
    fn peek(&self) -> Option<char> {
        self.text.get(self.at..)?.chars().next()
    }

    /// Take the next character at the cursor.
    fn bump(&mut self) -> Result<char> {
        let ch = self.peek().ok_or("the Nushell record ends early")?;
        self.at += ch.len_utf8();
        Ok(ch)
    }

    /// Drop the whitespace at the cursor.
    fn skip_space(&mut self) {
        let rest = self.text.get(self.at..).unwrap_or_default();
        let trimmed = rest.trim_start();
        self.at = self.text.len() - trimmed.len();
    }
}

// endregion: --- NuLiteral
