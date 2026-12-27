//! The outline and definitions walks: one definition rule, two shapes.

use std::path::Path;

use serde_json::Value as JsonValue;

use super::super::super::builtin_tool::CancelProbe;

use super::super::super::{ErrorRecord, resolve_fs_path};
use super::super::args::{DefinitionsArgs, OutlineArgs};
use super::super::grammar::GrammarStores;
use super::super::page::Page;
use super::super::walk::{SourceFile, WalkOutcome, WalkTally, walk_language_files};
use super::cancelled;

/// The entry cap outline and definitions apply when a call names none.
const DEFAULT_MAX_ENTRIES: usize = 1000;

pub(in crate::tools::handler::tree_sitter) fn outline_logic(
    stores: &GrammarStores,
    args: &OutlineArgs,
    cwd: &Path,
    stop: &CancelProbe,
) -> Result<JsonValue, ErrorRecord> {
    let resolved = resolve_fs_path(&args.path, cwd);
    let language = args.language.as_str();
    let limit = args.page.page_size(DEFAULT_MAX_ENTRIES);
    let page = args.page.page(DEFAULT_MAX_ENTRIES);
    let mut definitions = Vec::new();

    if resolved.is_dir() {
        let mut tally = WalkTally::capped(limit);
        let outcome = walk_language_files(
            stores,
            &resolved,
            language,
            &mut tally,
            &mut || stop.stop(),
            |file, text, tree, tally| {
                let parsed = SourceFile {
                    file: Some(file),
                    text,
                    tree,
                };
                definitions.extend(outline_entries(
                    parsed.tree.root_node(),
                    language,
                    &parsed,
                    tally,
                ));
            },
        );
        if matches!(outcome, WalkOutcome::Cancelled) {
            return Err(cancelled());
        }
        return Ok(serde_json::json!({
            "file": args.path,
            "language": language,
            "definitions": definitions,
            "total": tally.total,
            "truncated": tally.truncated,
            "files": tally.files,
            "unreadable": tally.unreadable,
        }));
    }

    let (source, tree) = stores.get_or_parse(&resolved, language)?;
    let parsed = SourceFile {
        file: None,
        text: source.as_str(),
        tree: &tree,
    };
    let (definitions, total, truncated) = match page {
        Some(page) => {
            let (definitions, total) =
                outline_page(parsed.tree.root_node(), language, &parsed, page);
            (definitions, total, page.truncated(total))
        }
        None => {
            let mut tally = WalkTally::capped(limit);
            let definitions =
                outline_entries(parsed.tree.root_node(), language, &parsed, &mut tally);
            (definitions, tally.total, tally.truncation())
        }
    };
    let mut payload = serde_json::json!({
        "file": args.path,
        "language": language,
        "definitions": definitions,
        "total": total,
        "truncated": truncated,
    });
    if let Some(page) = page {
        payload["offset"] = JsonValue::from(page.offset);
        payload["limit"] = JsonValue::from(page.limit);
    }
    Ok(payload)
}

/// The definitions under `node`, each carrying the definitions nested inside it.
///
/// A node that is not itself a definition declares no level: the walk descends
/// through it, so members of a container the rule does not recognise still land
/// under their nearest named ancestor.
///
/// The tally's cap bounds the entries the whole walk keeps, nested levels
/// included, in source order: an entry past the cap is counted but not built,
/// and its descendants are counted without being kept.
fn outline_entries(
    node: tree_sitter::Node<'_>,
    language: &str,
    source: &SourceFile<'_>,
    tally: &mut WalkTally,
) -> Vec<JsonValue> {
    let mut entries = Vec::new();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        match definition_of(child, language, source.text.as_bytes()) {
            Some((name, _body)) => {
                let keep = tally.found();
                let children = outline_entries(child, language, source, tally);
                if keep {
                    let mut entry = definition_entry(child, &name);
                    if let Some(file) = source.file {
                        entry.insert("file".to_string(), JsonValue::String(file.to_string()));
                    }
                    entry.insert("children".to_string(), JsonValue::Array(children));
                    entries.push(JsonValue::Object(entry));
                }
            }
            None => entries.extend(outline_entries(child, language, source, tally)),
        }
    }
    entries
}

/// One page of the flat pre-order definition sequence, and the sequence's full
/// length.
///
/// A sliced entry keeps its original depth and attaches to its nearest kept
/// ancestor, so an entry whose ancestors fall outside the page still indents
/// where the full list would put it.
fn outline_page(
    node: tree_sitter::Node<'_>,
    language: &str,
    source: &SourceFile<'_>,
    page: Page,
) -> (Vec<JsonValue>, usize) {
    let mut flat = Vec::new();
    outline_flat(node, language, source, 0, &mut flat);
    let total = flat.len();
    let start = page.offset.min(total);
    let end = page.offset.saturating_add(page.limit).min(total);
    (nest_page(&flat[start..end]), total)
}

/// Every definition under `node`, in pre-order, with its definition depth.
fn outline_flat(
    node: tree_sitter::Node<'_>,
    language: &str,
    source: &SourceFile<'_>,
    depth: usize,
    flat: &mut Vec<(usize, serde_json::Map<String, JsonValue>)>,
) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        match definition_of(child, language, source.text.as_bytes()) {
            Some((name, _body)) => {
                flat.push((depth, definition_entry(child, &name)));
                outline_flat(child, language, source, depth + 1, flat);
            }
            None => outline_flat(child, language, source, depth, flat),
        }
    }
}

/// The sliced entries as a forest: each attaches to its nearest kept ancestor.
fn nest_page(slice: &[(usize, serde_json::Map<String, JsonValue>)]) -> Vec<JsonValue> {
    struct Node {
        depth: usize,
        entry: serde_json::Map<String, JsonValue>,
        children: Vec<usize>,
    }

    fn build(id: usize, arena: &[Node]) -> JsonValue {
        let node = &arena[id];
        let mut entry = node.entry.clone();
        let children: Vec<JsonValue> = node.children.iter().map(|&c| build(c, arena)).collect();
        entry.insert("children".to_string(), JsonValue::Array(children));
        JsonValue::Object(entry)
    }

    let mut arena: Vec<Node> = Vec::new();
    let mut roots = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    for (depth, entry) in slice {
        while let Some(&top) = stack.last() {
            if arena[top].depth >= *depth {
                stack.pop();
            } else {
                break;
            }
        }
        let mut entry = entry.clone();
        entry.insert("depth".to_string(), JsonValue::from(*depth));
        let id = arena.len();
        arena.push(Node {
            depth: *depth,
            entry,
            children: Vec::new(),
        });
        match stack.last() {
            Some(&parent) => arena[parent].children.push(id),
            None => roots.push(id),
        }
        stack.push(id);
    }
    roots.iter().map(|&id| build(id, &arena)).collect()
}

pub(in crate::tools::handler::tree_sitter) fn definitions_logic(
    stores: &GrammarStores,
    args: &DefinitionsArgs,
    cwd: &Path,
    stop: &CancelProbe,
) -> Result<JsonValue, ErrorRecord> {
    let resolved = resolve_fs_path(&args.path, cwd);
    let language = args.language.as_str();
    let limit = args.page.page_size(DEFAULT_MAX_ENTRIES);
    let page = args.page.page(DEFAULT_MAX_ENTRIES);
    let mut definitions = Vec::new();

    if resolved.is_dir() {
        let mut tally = WalkTally::capped(limit);
        let outcome = walk_language_files(
            stores,
            &resolved,
            language,
            &mut tally,
            &mut || stop.stop(),
            |file, text, tree, tally| {
                let parsed = SourceFile {
                    file: Some(file),
                    text,
                    tree,
                };
                collect_definitions(
                    parsed.tree.root_node(),
                    language,
                    &parsed,
                    tally,
                    &mut definitions,
                );
            },
        );
        if matches!(outcome, WalkOutcome::Cancelled) {
            return Err(cancelled());
        }
        return Ok(serde_json::json!({
            "file": args.path,
            "language": language,
            "definitions": definitions,
            "total": tally.total,
            "truncated": tally.truncated,
            "files": tally.files,
            "unreadable": tally.unreadable,
        }));
    }

    let (source, tree) = stores.get_or_parse(&resolved, language)?;
    let parsed = SourceFile {
        file: None,
        text: source.as_str(),
        tree: &tree,
    };
    let mut tally = match page {
        Some(page) => WalkTally::paged(page),
        None => WalkTally::capped(limit),
    };
    collect_definitions(
        parsed.tree.root_node(),
        language,
        &parsed,
        &mut tally,
        &mut definitions,
    );
    let mut payload = serde_json::json!({
        "file": args.path,
        "language": language,
        "definitions": definitions,
        "total": tally.total,
        "truncated": tally.truncation(),
    });
    if let Some(page) = page {
        payload["offset"] = JsonValue::from(page.offset);
        payload["limit"] = JsonValue::from(page.limit);
    }
    Ok(payload)
}

/// Every definition under `node`, in source order, flattened; the tally keeps
/// the rows of the answer and counts the rest.
fn collect_definitions(
    node: tree_sitter::Node<'_>,
    language: &str,
    source: &SourceFile<'_>,
    tally: &mut WalkTally,
    definitions: &mut Vec<JsonValue>,
) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if let Some((name, body)) = definition_of(child, language, source.text.as_bytes())
            && tally.found()
        {
            let mut entry = definition_entry(child, &name);
            if let Some(file) = source.file {
                entry.insert("file".to_string(), JsonValue::String(file.to_string()));
            }
            entry.insert(
                "header".to_string(),
                JsonValue::String(definition_header(child, body, source.text.as_bytes())),
            );
            definitions.push(JsonValue::Object(entry));
        }
        collect_definitions(child, language, source, tally, definitions);
    }
}

/// Expression kinds that wear a definition's shape: each carries both a `name`
/// and a `body` field, and each declares nothing.
///
/// The field rule reads shape, so these kinds are excluded by name, read from
/// the installed grammars' own node-kind metadata. A Rust struct literal
/// (`Point { x: 1 }`), a Java enhanced `for` (its loop variable is the `name`
/// field, its block the `body`), and a class, a function, or a generator in
/// expression position all name a node and open a body while declaring no
/// definition. Every other kind keeps the field rule, so the rule stays
/// grammar-agnostic wherever shape is enough.
const DECLARATION_SHAPED_EXPRESSIONS: &[&str] = &[
    "struct_expression",
    "enhanced_for_statement",
    "class",
    "function_expression",
    "generator_function",
];

/// A grammar kind that declares a definition through fields other than the
/// default `name` and `body`.
struct FieldShapedDefinition {
    /// The grammar's name: the `language` the tools take.
    grammar: &'static str,
    /// The grammar's node kind that declares.
    kind: &'static str,
    /// The field whose text is the declared name.
    name_field: &'static str,
    /// The field whose node opens the body.
    body_field: &'static str,
}

/// Kinds whose declaration is carried by grammar-specific fields, keyed by
/// grammar and node kind.
///
/// A nix `binding` declares through `attrpath` and `expression`, and nix carries
/// no kind with a `name` field at all, so this row is the only way a binding
/// reports a definition. Kotlin is not here and cannot be: its node metadata
/// carries no `name` field, its identifiers are positional children, so no
/// field-shaped rule names a Kotlin definition. Every other installed grammar
/// declares through `name` and `body` and needs no row.
const FIELD_SHAPED_DEFINITIONS: &[FieldShapedDefinition] = &[FieldShapedDefinition {
    grammar: "nix",
    kind: "binding",
    name_field: "attrpath",
    body_field: "expression",
}];

/// The field names that carry a declaration of `kind` in `grammar`: the row's
/// fields when the table holds one, the default `name` and `body` otherwise.
fn definition_fields(grammar: &str, kind: &str) -> (&'static str, &'static str) {
    FIELD_SHAPED_DEFINITIONS
        .iter()
        .find(|row| row.grammar == grammar && row.kind == kind)
        .map_or(("name", "body"), |row| (row.name_field, row.body_field))
}

/// A definition node's own name and the node that opens its scope, read from
/// the grammar's field metadata.
///
/// A definition declares a name through a `name` field and opens a body through
/// a `body` field: a function, a type with a body, a module, a class, a method.
/// The rule reads fields, never node kinds, so it holds for every installed
/// grammar instead of a per-language list; a kind whose grammar names its
/// declaration through other fields takes its field names from
/// [`FIELD_SHAPED_DEFINITIONS`]. The kinds in
/// [`DECLARATION_SHAPED_EXPRESSIONS`] are the exception: an expression with the
/// same two fields declares nothing. A grammar's container that declares no
/// name (Rust's `impl` block) is not a definition, and the members it encloses
/// attach to the nearest named ancestor.
fn definition_of<'tree>(
    node: tree_sitter::Node<'tree>,
    language: &str,
    source: &[u8],
) -> Option<(String, tree_sitter::Node<'tree>)> {
    if DECLARATION_SHAPED_EXPRESSIONS.contains(&node.kind()) {
        return None;
    }
    let (name_field, body_field) = definition_fields(language, node.kind());
    let name_node = node.child_by_field_name(name_field)?;
    let body = node.child_by_field_name(body_field)?;
    let name = name_node.utf8_text(source).ok()?.trim();
    if name.is_empty() {
        return None;
    }
    Some((name.to_string(), body))
}

/// The fields every definition entry carries: the grammar's kind, the declared
/// name, and the node's position.
fn definition_entry(node: tree_sitter::Node<'_>, name: &str) -> serde_json::Map<String, JsonValue> {
    let start = node.start_position();
    let end = node.end_position();
    let mut entry = serde_json::Map::new();
    entry.insert(
        "kind".to_string(),
        JsonValue::String(node.kind().to_string()),
    );
    entry.insert("name".to_string(), JsonValue::String(name.to_string()));
    entry.insert("start_row".to_string(), JsonValue::from(start.row));
    entry.insert("start_col".to_string(), JsonValue::from(start.column));
    entry.insert("end_row".to_string(), JsonValue::from(end.row));
    entry.insert("end_col".to_string(), JsonValue::from(end.column));
    entry.insert("start_byte".to_string(), JsonValue::from(node.start_byte()));
    entry.insert("end_byte".to_string(), JsonValue::from(node.end_byte()));
    entry
}

/// The declaration header of `node`: the text from the declaration start up to
/// the start of its body, with each run of whitespace collapsed so a multi-line
/// header stays one line.
fn definition_header(
    node: tree_sitter::Node<'_>,
    body: tree_sitter::Node<'_>,
    source: &[u8],
) -> String {
    let text = source
        .get(node.start_byte()..body.start_byte())
        .unwrap_or_default();
    String::from_utf8_lossy(text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
