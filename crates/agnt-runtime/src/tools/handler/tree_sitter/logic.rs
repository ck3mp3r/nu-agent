use std::path::Path;

use serde_json::Value as JsonValue;
use tree_sitter::{Query, QueryCursor, StreamingIterator};

use super::super::{ErrorRecord, ToolErrorKind, resolve_fs_path_for_cwd};
use super::args::{DefinitionsArgs, NodesArgs, OutlineArgs, QueryArgs, RefsArgs, TreeArgs};
use super::grammar::GrammarStores;

pub(super) fn query_logic(
    stores: &GrammarStores,
    args: &QueryArgs,
    cwd: &Path,
) -> Result<JsonValue, ErrorRecord> {
    let resolved = resolve_fs_path_for_cwd(&args.path, cwd);
    let language = args.language.as_str();
    let (source, tree) = stores.get_or_parse(&resolved, language)?;
    let grammar = stores.get_grammar(&resolved, language)?;
    let query = Query::new(&grammar.language, &args.query).map_err(|e| {
        ErrorRecord::new(
            ToolErrorKind::InvalidArgs,
            format!("Invalid tree-sitter query: {e}"),
        )
    })?;
    let max_matches = args.max_matches.unwrap_or(100);
    let include_text = args.include_text.unwrap_or(true);
    let root = tree.root_node();
    let mut cursor = QueryCursor::new();
    let mut results = Vec::new();
    let mut total = 0;
    let mut matches_iter = cursor.matches(&query, root, source.as_bytes());
    while let Some(m) = matches_iter.next() {
        total += 1;
        if results.len() >= max_matches {
            continue;
        }
        let mut captures_map = serde_json::Map::new();
        for cap in m.captures {
            let cap_name = query.capture_names()[cap.index as usize].to_string();
            if let Some(filter) = &args.captures
                && !filter.contains(&cap_name)
            {
                continue;
            }
            let node = cap.node;
            let text = if include_text {
                serde_json::Value::String(
                    node.utf8_text(source.as_bytes()).unwrap_or("").to_string(),
                )
            } else {
                serde_json::Value::Null
            };
            let start = node.start_position();
            let end = node.end_position();
            captures_map.insert(
                cap_name,
                serde_json::json!({
                    "text": text,
                    "start_row": start.row,
                    "start_col": start.column,
                    "end_row": end.row,
                    "end_col": end.column,
                    "start_byte": node.start_byte(),
                    "end_byte": node.end_byte(),
                }),
            );
        }
        results.push(serde_json::json!({
            "pattern_index": m.pattern_index,
            "captures": captures_map,
        }));
    }
    let truncated = total > results.len();
    Ok(serde_json::json!({
        "file": args.path,
        "language": language,
        "matches": results,
        "truncated": truncated,
        "total_matches": total,
    }))
}

pub(super) fn nodes_logic(
    stores: &GrammarStores,
    args: &NodesArgs,
    cwd: &Path,
) -> Result<JsonValue, ErrorRecord> {
    let resolved = resolve_fs_path_for_cwd(&args.path, cwd);
    let language = args.language.as_str();
    let (source, tree) = stores.get_or_parse(&resolved, language)?;
    let max_results = args.max_matches.unwrap_or(200);
    let include_text = args.include_text.unwrap_or(false);
    let root = tree.root_node();
    let mut nodes = Vec::new();
    let mut total = 0;
    let mut queue = std::collections::VecDeque::from([root]);
    while let Some(node) = queue.pop_front() {
        if node.kind() == args.node_type {
            total += 1;
            if nodes.len() < max_results {
                let start = node.start_position();
                let end = node.end_position();
                let text = if include_text {
                    serde_json::Value::String(
                        node.utf8_text(source.as_bytes()).unwrap_or("").to_string(),
                    )
                } else {
                    serde_json::Value::Null
                };
                nodes.push(serde_json::json!({
                    "start_row": start.row,
                    "start_col": start.column,
                    "end_row": end.row,
                    "end_col": end.column,
                    "start_byte": node.start_byte(),
                    "end_byte": node.end_byte(),
                    "text": text,
                }));
            }
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            queue.push_back(child);
        }
    }
    let truncated = total > nodes.len();
    Ok(serde_json::json!({
        "file": args.path,
        "language": language,
        "node_type": args.node_type,
        "nodes": nodes,
        "total": total,
        "truncated": truncated,
    }))
}

pub(super) fn refs_logic(
    stores: &GrammarStores,
    args: &RefsArgs,
    cwd: &Path,
) -> Result<JsonValue, ErrorRecord> {
    let resolved = resolve_fs_path_for_cwd(&args.path, cwd);
    let language = args.language.as_str();
    let (source, tree) = stores.get_or_parse(&resolved, language)?;
    let max_matches = args.max_matches.unwrap_or(100);
    let root = tree.root_node();
    let mut matches = Vec::new();
    let mut total = 0;
    let mut queue = std::collections::VecDeque::from([root]);
    while let Some(node) = queue.pop_front() {
        let kind = node.kind();
        if (kind == "identifier" || kind == "type_identifier")
            && node.utf8_text(source.as_bytes()).ok() == Some(args.name.as_str())
        {
            total += 1;
            if matches.len() >= max_matches {
                continue;
            }
            let start = node.start_position();
            let end = node.end_position();
            matches.push(serde_json::json!({
                "pattern_index": 0,
                "captures": {
                    "name": {
                        "text": args.name,
                        "start_row": start.row,
                        "start_col": start.column,
                        "end_row": end.row,
                        "end_col": end.column,
                        "start_byte": node.start_byte(),
                        "end_byte": node.end_byte(),
                    }
                }
            }));
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            queue.push_back(child);
        }
    }
    let truncated = total > matches.len();
    Ok(serde_json::json!({
        "file": args.path,
        "language": language,
        "matches": matches,
        "truncated": truncated,
        "total_matches": total,
    }))
}

pub(super) fn tree_logic(
    stores: &GrammarStores,
    args: &TreeArgs,
    cwd: &Path,
) -> Result<JsonValue, ErrorRecord> {
    let resolved = resolve_fs_path_for_cwd(&args.path, cwd);
    let language = args.language.as_str();
    let (source, tree) = stores.get_or_parse(&resolved, language)?;
    let root = tree.root_node();
    let sexp = match args.max_depth {
        Some(depth) => node_to_sexp(root, source.as_bytes(), depth, 0),
        None => root.to_sexp(),
    };
    Ok(serde_json::json!({
        "file": args.path,
        "language": language,
        "tree": sexp,
    }))
}

fn node_to_sexp(
    node: tree_sitter::Node,
    source: &[u8],
    max_depth: usize,
    current_depth: usize,
) -> String {
    if current_depth >= max_depth {
        return "...".to_string();
    }
    let kind = node.kind();
    let mut cursor = node.walk();
    let children: Vec<_> = node.children(&mut cursor).collect();
    if children.is_empty() {
        if node.is_named() {
            format!("({kind})")
        } else {
            format!("\"{}\"", node.utf8_text(source).unwrap_or(""))
        }
    } else {
        let child_strs: Vec<String> = children
            .into_iter()
            .map(|c| node_to_sexp(c, source, max_depth, current_depth + 1))
            .collect();
        format!("({kind} {})", child_strs.join(" "))
    }
}

pub(super) fn outline_logic(
    stores: &GrammarStores,
    args: &OutlineArgs,
    cwd: &Path,
) -> Result<JsonValue, ErrorRecord> {
    let resolved = resolve_fs_path_for_cwd(&args.path, cwd);
    let language = args.language.as_str();
    let (source, tree) = stores.get_or_parse(&resolved, language)?;
    let mut total = 0;
    let definitions = outline_entries(tree.root_node(), language, source.as_bytes(), &mut total);
    Ok(serde_json::json!({
        "file": args.path,
        "language": language,
        "definitions": definitions,
        "total": total,
    }))
}

/// The definitions under `node`, each carrying the definitions nested inside it.
///
/// A node that is not itself a definition declares no level: the walk descends
/// through it, so members of a container the rule does not recognise still land
/// under their nearest named ancestor.
fn outline_entries(
    node: tree_sitter::Node<'_>,
    language: &str,
    source: &[u8],
    total: &mut usize,
) -> Vec<JsonValue> {
    let mut entries = Vec::new();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        match definition_of(child, language, source) {
            Some((name, _body)) => {
                *total += 1;
                let mut entry = definition_entry(child, &name);
                let children = outline_entries(child, language, source, total);
                entry.insert("children".to_string(), JsonValue::Array(children));
                entries.push(JsonValue::Object(entry));
            }
            None => entries.extend(outline_entries(child, language, source, total)),
        }
    }
    entries
}

pub(super) fn definitions_logic(
    stores: &GrammarStores,
    args: &DefinitionsArgs,
    cwd: &Path,
) -> Result<JsonValue, ErrorRecord> {
    let resolved = resolve_fs_path_for_cwd(&args.path, cwd);
    let language = args.language.as_str();
    let (source, tree) = stores.get_or_parse(&resolved, language)?;
    let mut definitions = Vec::new();
    collect_definitions(
        tree.root_node(),
        language,
        source.as_bytes(),
        &mut definitions,
    );
    let total = definitions.len();
    Ok(serde_json::json!({
        "file": args.path,
        "language": language,
        "definitions": definitions,
        "total": total,
    }))
}

/// Every definition under `node`, in source order, flattened.
fn collect_definitions(
    node: tree_sitter::Node<'_>,
    language: &str,
    source: &[u8],
    definitions: &mut Vec<JsonValue>,
) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if let Some((name, body)) = definition_of(child, language, source) {
            let mut entry = definition_entry(child, &name);
            entry.insert(
                "signature".to_string(),
                JsonValue::String(definition_signature(child, body, source)),
            );
            definitions.push(JsonValue::Object(entry));
        }
        collect_definitions(child, language, source, definitions);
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

/// The declaration text of `node` up to the start of its body, with each run of
/// whitespace collapsed so a multi-line signature stays one line.
fn definition_signature(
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
