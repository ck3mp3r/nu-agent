//! Shared fixtures for the grammar-backed AST tool tests.

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Instant;

pub(crate) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The shared-library extension the host platform uses for grammars.
pub(crate) fn library_extension() -> &'static str {
    if cfg!(target_os = "windows") {
        "dll"
    } else if cfg!(target_os = "macos") {
        "dylib"
    } else {
        "so"
    }
}

/// The host's compiled grammar for `language`, when the OS cache holds one.
pub(crate) fn host_grammar(language: &str) -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    let candidate = PathBuf::from(home)
        .join(".cache")
        .join("tree-sitter")
        .join("lib")
        .join(format!("{language}.{}", library_extension()));
    candidate.is_file().then_some(candidate)
}

/// A private tree-sitter environment, restored on drop.
pub(crate) struct GrammarEnv {
    _root: tempfile::TempDir,
    previous_tree_sitter_dir: Option<OsString>,
    previous_xdg_cache_home: Option<OsString>,
}

impl GrammarEnv {
    /// Install the private environment for `language`. Returns `None` when the
    /// host has no compiled grammar of that name to copy.
    pub(crate) fn install(language: &str) -> Result<Option<Self>> {
        let Some(grammar) = host_grammar(language) else {
            return Ok(None);
        };
        let tempdir_started = Instant::now();
        let root = tempfile::tempdir()?;
        let tempdir_ms = tempdir_started.elapsed().as_millis();

        let config_started = Instant::now();
        // A parser directory holding a `tree-sitter-<language>` grammar repo.
        let parsers = root.path().join("parsers");
        std::fs::create_dir_all(parsers.join(format!("tree-sitter-{language}")))?;

        // The tree-sitter config that names that parser directory.
        let config_dir = root.path().join("config");
        std::fs::create_dir_all(&config_dir)?;
        std::fs::write(
            config_dir.join("config.json"),
            serde_json::json!({ "parser-directories": [parsers] }).to_string(),
        )?;
        let config_ms = config_started.elapsed().as_millis();

        let copy_started = Instant::now();
        // The OS grammar cache holding the copied compiled grammar.
        let lib_dir = root.path().join("cache").join("tree-sitter").join("lib");
        std::fs::create_dir_all(&lib_dir)?;
        let bytes = std::fs::copy(
            &grammar,
            lib_dir.join(format!("{language}.{}", library_extension())),
        )?;
        let copy_ms = copy_started.elapsed().as_millis();
        let total_ms = tempdir_ms + config_ms + copy_ms;
        eprintln!(
            "[grammar-fixture] tempdir={tempdir_ms}ms config={config_ms}ms copy={copy_ms}ms total={total_ms}ms bytes={bytes}"
        );

        let previous_tree_sitter_dir = std::env::var_os("TREE_SITTER_DIR");
        let previous_xdg_cache_home = std::env::var_os("XDG_CACHE_HOME");
        unsafe {
            std::env::set_var("TREE_SITTER_DIR", &config_dir);
            std::env::set_var("XDG_CACHE_HOME", root.path().join("cache"));
        }

        Ok(Some(Self {
            _root: root,
            previous_tree_sitter_dir,
            previous_xdg_cache_home,
        }))
    }
}

impl Drop for GrammarEnv {
    fn drop(&mut self) {
        match self.previous_tree_sitter_dir.take() {
            Some(value) => unsafe { std::env::set_var("TREE_SITTER_DIR", value) },
            None => unsafe { std::env::remove_var("TREE_SITTER_DIR") },
        }
        match self.previous_xdg_cache_home.take() {
            Some(value) => unsafe { std::env::set_var("XDG_CACHE_HOME", value) },
            None => unsafe { std::env::remove_var("XDG_CACHE_HOME") },
        }
    }
}

/// A small Rust source with two functions and three `Status` occurrences.
const SOURCE: &str = "struct Status { ready: bool }\n\nfn process(status: Status) -> bool {\n    status.ready\n}\n\nfn main() {\n    let s = Status { ready: true };\n    process(s);\n}\n";

/// Write `SOURCE` into a tempdir and return the directory and file path.
pub(crate) fn write_source() -> Result<(tempfile::TempDir, PathBuf)> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("sample.rs");
    std::fs::write(&path, SOURCE)?;
    Ok((dir, path))
}

/// Write `source` into a tempdir as `fixture.<extension>` and return the
/// directory and file path.
pub(crate) fn write_fixture(source: &str, extension: &str) -> Result<(tempfile::TempDir, PathBuf)> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join(format!("fixture.{extension}"));
    std::fs::write(&path, source)?;
    Ok((dir, path))
}

// endregion: --- Fixtures

// region:    --- Output

/// The single JSON block a tool answered with. A call that answers with text
/// or several blocks has no JSON to read, so it fails the test that asks.
pub(crate) fn tool_json(output: crate::types::ToolOutput) -> Result<serde_json::Value> {
    output
        .as_json()
        .cloned()
        .ok_or_else(|| "the tool must answer with one JSON block".into())
}

// endregion: --- Output

// region:    --- Entries

/// The tool's `definitions` array.
pub(crate) fn definitions(output: &serde_json::Value) -> Result<&[serde_json::Value]> {
    output["definitions"]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| "output must carry a definitions array".into())
}

/// Each entry's `name`, in output order.
pub(crate) fn entry_names(entries: &[serde_json::Value]) -> Result<Vec<&str>> {
    entries
        .iter()
        .map(|entry| {
            entry["name"]
                .as_str()
                .ok_or_else(|| "an entry must carry a name".into())
        })
        .collect()
}

/// An entry's nested entries.
pub(crate) fn entry_children(entry: &serde_json::Value) -> Result<&[serde_json::Value]> {
    entry["children"]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| "an outline entry must carry children".into())
}

// endregion: --- Entries

// region:    --- Positions

/// A node position as the payload carries it: raw zero-based row and column,
/// and byte offsets into the file. A face displays each value plus one.
#[derive(Debug, PartialEq)]
pub(crate) struct Span {
    pub(crate) start_row: u64,
    pub(crate) start_col: u64,
    pub(crate) end_row: u64,
    pub(crate) end_col: u64,
    pub(crate) start_byte: u64,
    pub(crate) end_byte: u64,
}

impl Span {
    /// The span of `text` in `source`: where it starts and the first byte past
    /// its end. Derived from the fixture text alone, so it is independent of
    /// the parser.
    pub(crate) fn of(source: &str, text: &str) -> Result<Self> {
        let start = source
            .find(text)
            .ok_or("the fixture must hold the node text")?;
        let end = start + text.len();
        let (start_row, start_col) = row_col(source, start)?;
        let (end_row, end_col) = row_col(source, end)?;
        Ok(Self {
            start_row,
            start_col,
            end_row,
            end_col,
            start_byte: start as u64,
            end_byte: end as u64,
        })
    }
}

/// The position an entry carries, read from its six position fields.
///
/// A missing or non-numeric field is an error, so an entry that lost its
/// position fails the test that reads it.
pub(crate) fn entry_span(entry: &serde_json::Value) -> Result<Span> {
    Ok(Span {
        start_row: entry_number(entry, "start_row")?,
        start_col: entry_number(entry, "start_col")?,
        end_row: entry_number(entry, "end_row")?,
        end_col: entry_number(entry, "end_col")?,
        start_byte: entry_number(entry, "start_byte")?,
        end_byte: entry_number(entry, "end_byte")?,
    })
}

fn entry_number(entry: &serde_json::Value, field: &str) -> Result<u64> {
    entry
        .get(field)
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| format!("an entry must carry a numeric {field}").into())
}

/// The zero-based row and byte column of `byte` in `source`.
fn row_col(source: &str, byte: usize) -> Result<(u64, u64)> {
    let prefix = source
        .get(..byte)
        .ok_or("the byte offset must split the fixture")?;
    let row = prefix.matches('\n').count() as u64;
    let col = prefix.rsplit('\n').next().map_or(0, str::len) as u64;
    Ok((row, col))
}

// endregion: --- Positions
