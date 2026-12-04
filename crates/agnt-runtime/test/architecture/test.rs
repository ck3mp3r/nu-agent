//! Architecture bans read from the source itself: typed identity on the record
//! payloads, and one content face on a settled tool result.
//!
//! Typed identity is a structure test: an identity field is a newtype, never a
//! bare `String`. This test reads the kernel record vocabulary's source and
//! fails when a payload declares an identity field as a `String`.
//!
//! The scope is the record stream — the one log every surface folds, and the
//! vocabulary that carries identity. Identity minted outside this process is
//! text by design: the lifecycle and control rows name an external task and a
//! session the way the outside world spells them, and a prompt record carries
//! the peer's task id for the same reason. Identity this process mints is typed.
//!
//! A settled tool result is the same shape of rule: the record carries the one
//! content face the model received, and the producer never parses that text to
//! classify it. A second, parsed face would leave two answers to "what does this
//! result contain" and let a drawer read whichever it found first.

use std::path::{Path, PathBuf};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

const RECORDS_FILE: &str = "../agnt-kernel/src/records.rs";

/// The record vocabulary, as the crate splits it: the root file plus the topical
/// submodules that declare payloads of their own.
const RECORD_FILES: [&str; 3] = [
    RECORDS_FILE,
    "../agnt-kernel/src/records/permission.rs",
    "../agnt-kernel/src/records/compaction.rs",
];

/// The hook chain's settled-outcome publisher: the one site that turns a tool
/// result into a record.
const OUTCOME_PRODUCER: &str = "src/hook/chain/outcome.rs";

/// Every payload type the record stream hands a consumer.
const RECORD_HEADERS: [&str; 11] = [
    "pub struct PromptRecord {",
    "pub struct PromptStamps {",
    "pub enum InferenceRecord {",
    "pub enum TurnRecord {",
    "pub enum ToolRecord {",
    "pub struct ToolCall {",
    "pub struct ToolOutcome {",
    "pub enum PermissionRecord {",
    "pub struct NoticeRecord {",
    "pub enum CompactionRecord {",
    "pub enum SessionLifecycle {",
];
const BARE_STRING_TYPES: [&str; 2] = ["String", "Option<String>"];

/// Identity fields this process never mints: the peer or the world outside owns
/// the value, so it crosses the boundary as the text it arrived as.
const EXTERNALLY_MINTED_IDENTITIES: [&str; 1] = ["task_id"];

#[test]
fn test_architecture_typed_identity_record_payloads_are_typed() -> Result<()> {
    // -- Setup & Fixtures
    let source = record_source()?;

    // -- Exec
    let mut violations = Vec::new();
    for header in RECORD_HEADERS {
        let body = braced_block(&source, header)?;
        violations.extend(bare_string_identity_fields(body));
    }

    // -- Check
    assert!(
        violations.is_empty(),
        "record payloads declare bare String identity fields: {violations:?}"
    );
    Ok(())
}

#[test]
fn test_architecture_typed_identity_check_flags_a_bare_string_id() -> Result<()> {
    // -- Setup & Fixtures: inline and block field shapes, plus the three shapes
    // the check must leave alone (a newtype identity, a non-identity String, an
    // identity the world outside this process mints).
    let body = concat!(
        "    ToolStarted { call_id: String },\n",
        "    CompactionFailed {\n",
        "        source: String,\n",
        "        request_id: Option<String>,\n",
        "    },\n",
        "    SystemMessage { kind: SystemKind, tool_id: String },\n",
        "    PermissionRequested { request_id: RequestId, reason: String },\n",
        "    SessionStarted { session_identity: String },\n",
        "    PromptAccepted { task_id: Option<String>, text: String },\n",
    );

    // -- Exec
    let violations = bare_string_identity_fields(body);

    // -- Check
    assert_eq!(
        violations,
        vec![
            "call_id".to_string(),
            "request_id".to_string(),
            "tool_id".to_string()
        ]
    );
    Ok(())
}

/// THE `ToolOutcome` struct SHALL carry no parsed face beside the result text a
/// model received: the record holds one content face, never a re-serialization
/// of it.
#[test]
fn test_architecture_tool_outcome_carries_one_content_face() -> Result<()> {
    // -- Setup & Fixtures
    let source = record_source()?;
    let body = braced_block(&source, "pub struct ToolOutcome {")?;

    // -- Exec
    let fields = declared_fields(body);

    // -- Check
    assert!(
        !fields.contains(&"payload"),
        "ToolOutcome carries a parsed face beside `text`: {fields:?}"
    );
    Ok(())
}

/// THE outcome producer SHALL NOT parse the result text to classify it: what
/// the content is, the tool kind answers.
#[test]
fn test_architecture_outcome_producer_does_not_parse_the_result_text() -> Result<()> {
    // -- Setup & Fixtures
    let source = std::fs::read_to_string(crate_path(OUTCOME_PRODUCER))?;

    // -- Check
    assert!(
        !source.contains("serde_json::from_str"),
        "the outcome producer parses the result text to classify it"
    );
    Ok(())
}

// region:    --- Test Support

fn crate_path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

/// The record vocabulary's source, whole: the root file and every submodule
/// that declares a payload of its own.
fn record_source() -> Result<String> {
    let mut source = String::new();
    for file in RECORD_FILES {
        source.push_str(&std::fs::read_to_string(crate_path(file))?);
        source.push('\n');
    }
    Ok(source)
}

/// The text between the braces that follow `header`.
fn braced_block<'a>(source: &'a str, header: &str) -> Result<&'a str> {
    let start = source
        .find(header)
        .ok_or_else(|| format!("`{header}` not found"))?
        + header.len();
    let mut depth = 1usize;
    for (offset, ch) in source[start..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Ok(&source[start..start + offset]);
                }
            }
            _ => {}
        }
    }
    Err(format!("`{header}` has no closing brace").into())
}

/// Field declarations typed as a bare `String` whose name marks an identity.
fn bare_string_identity_fields(body: &str) -> Vec<String> {
    let mut violations = Vec::new();
    let fields = body.replace(['{', '}', ','], "\n");
    for field in fields.lines() {
        let Some((declaration, type_)) = field.split_once(':') else {
            continue;
        };
        if !BARE_STRING_TYPES.contains(&type_.trim()) {
            continue;
        }
        let name = declaration.trim();
        if name.is_empty() || name.contains(char::is_whitespace) {
            continue;
        }
        if EXTERNALLY_MINTED_IDENTITIES.contains(&name) {
            continue;
        }
        if is_identity_name(name) {
            violations.push(name.to_string());
        }
    }
    violations
}

fn is_identity_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name == "id" || name.ends_with("_id")
}

/// The field names a record body declares, doc comments and attributes skipped.
fn declared_fields(body: &str) -> Vec<&str> {
    body.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.starts_with("///") || line.starts_with('#') {
                return None;
            }
            let (declaration, _) = line.split_once(':')?;
            declaration.trim().strip_prefix("pub ").map(str::trim)
        })
        .collect()
}

// endregion: --- Test Support
