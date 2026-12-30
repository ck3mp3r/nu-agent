use std::path::Path;

use serde_json::Value as JsonValue;
use tree_sitter::{Query, QueryCursor, StreamingIterator};

use super::super::builtin_tool::CancelProbe;

use super::super::{ErrorRecord, ToolErrorKind, resolve_fs_path};
use super::args::{NodesArgs, QueryArgs, RefsArgs, TreeArgs};
use super::grammar::GrammarStores;
use super::walk::{SourceFile, WalkOutcome, WalkTally, walk_language_files};

mod definitions;

pub(super) use definitions::{definitions_logic, outline_logic};

/// The record a stopped walk answers: the call produced no result, so no partial
/// row list rides back.
pub(super) fn cancelled() -> ErrorRecord {
    ErrorRecord::new(ToolErrorKind::Cancelled, "ast cancelled by user")
}

pub(super) fn query_logic(
    stores: &GrammarStores,
    args: &QueryArgs,
    cwd: &Path,
    stop: &CancelProbe,
) -> Result<JsonValue, ErrorRecord> {
    let resolved = resolve_fs_path(&args.path, cwd);
    let language = args.language.as_str();
    let limit = args.page.page_size(100);
    let page = args.page.page(100);
    let include_text = args.include_text.unwrap_or(true);
    let mut matches = Vec::new();

    if resolved.is_dir() {
        // A missing grammar leaves every matched file unreadable, and the walk
        // still reports the filter and the skip counts. A grammar that is there
        // compiles the query once, before any file runs it. A directory answer
        // keeps the cap and takes no offset.
        let mut tally = WalkTally::capped(limit);
        let grammar = stores.get_grammar(&resolved, language).ok();
        let query = match &grammar {
            Some(grammar) => Some(Query::new(&grammar.language, &args.query).map_err(|e| {
                ErrorRecord::new(
                    ToolErrorKind::InvalidArgs,
                    format!("Invalid tree-sitter query: {e}"),
                )
            })?),
            None => None,
        };
        let outcome = walk_language_files(
            stores,
            &resolved,
            language,
            &mut tally,
            &mut || stop.stop(),
            |file, text, tree, tally| {
                if let Some(query) = &query {
                    let parsed = SourceFile {
                        file: Some(file),
                        text,
                        tree,
                    };
                    query_file(query, args, &parsed, include_text, tally, &mut matches);
                }
            },
        );
        if matches!(outcome, WalkOutcome::Cancelled) {
            return Err(cancelled());
        }
        return Ok(serde_json::json!({
            "file": args.path,
            "language": language,
            "matches": matches,
            "truncated": tally.truncated,
            "total_matches": tally.total,
            "files": tally.files,
            "unreadable": tally.unreadable,
        }));
    }

    let (source, tree) = stores.get_or_parse(&resolved, language)?;
    let grammar = stores.get_grammar(&resolved, language)?;
    let query = Query::new(&grammar.language, &args.query).map_err(|e| {
        ErrorRecord::new(
            ToolErrorKind::InvalidArgs,
            format!("Invalid tree-sitter query: {e}"),
        )
    })?;
    let parsed = SourceFile {
        file: None,
        text: source.as_str(),
        tree: &tree,
    };
    let mut tally = match page {
        Some(page) => WalkTally::paged(page),
        None => WalkTally::capped(limit),
    };
    query_file(
        &query,
        args,
        &parsed,
        include_text,
        &mut tally,
        &mut matches,
    );
    let mut payload = serde_json::json!({
        "file": args.path,
        "language": language,
        "matches": matches,
        "truncated": tally.truncation(),
        "total_matches": tally.total,
    });
    if let Some(page) = page {
        payload["offset"] = JsonValue::from(page.offset);
        payload["limit"] = JsonValue::from(page.limit);
    }
    Ok(payload)
}

/// One file's query matches, appended to `out` while the cap allows.
fn query_file(
    query: &Query,
    args: &QueryArgs,
    source: &SourceFile<'_>,
    include_text: bool,
    tally: &mut WalkTally,
    out: &mut Vec<JsonValue>,
) {
    let mut cursor = QueryCursor::new();
    let mut matches_iter = cursor.matches(query, source.tree.root_node(), source.text.as_bytes());
    while let Some(m) = matches_iter.next() {
        if !tally.found() {
            continue;
        }
        let mut captures_map = serde_json::Map::new();
        for cap in m.captures() {
            let cap_name = query.capture_names()[cap.index as usize].to_string();
            if let Some(filter) = &args.captures
                && !filter.contains(&cap_name)
            {
                continue;
            }
            let node = cap.node;
            let text = if include_text {
                JsonValue::String(
                    node.utf8_text(source.text.as_bytes())
                        .unwrap_or("")
                        .to_string(),
                )
            } else {
                JsonValue::Null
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
        if let Some(file) = source.file {
            for capture in captures_map.values_mut() {
                if let Some(capture) = capture.as_object_mut() {
                    capture.insert("file".to_string(), JsonValue::String(file.to_string()));
                }
            }
        }
        let mut entry = serde_json::Map::new();
        entry.insert(
            "pattern_index".to_string(),
            JsonValue::from(m.pattern_index),
        );
        entry.insert("captures".to_string(), JsonValue::Object(captures_map));
        out.push(JsonValue::Object(entry));
    }
}

pub(super) fn nodes_logic(
    stores: &GrammarStores,
    args: &NodesArgs,
    cwd: &Path,
    stop: &CancelProbe,
) -> Result<JsonValue, ErrorRecord> {
    let resolved = resolve_fs_path(&args.path, cwd);
    let language = args.language.as_str();
    let limit = args.page.page_size(200);
    let page = args.page.page(200);
    let include_text = args.include_text.unwrap_or(false);
    let mut nodes = Vec::new();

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
                nodes_file(args, &parsed, include_text, tally, &mut nodes);
            },
        );
        if matches!(outcome, WalkOutcome::Cancelled) {
            return Err(cancelled());
        }
        return Ok(serde_json::json!({
            "file": args.path,
            "language": language,
            "node_type": args.node_type,
            "nodes": nodes,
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
    nodes_file(args, &parsed, include_text, &mut tally, &mut nodes);
    let mut payload = serde_json::json!({
        "file": args.path,
        "language": language,
        "node_type": args.node_type,
        "nodes": nodes,
        "total": tally.total,
        "truncated": tally.truncation(),
    });
    if let Some(page) = page {
        payload["offset"] = JsonValue::from(page.offset);
        payload["limit"] = JsonValue::from(page.limit);
    }
    Ok(payload)
}

/// One file's nodes of the asked type, appended to `out` while the cap allows.
fn nodes_file(
    args: &NodesArgs,
    source: &SourceFile<'_>,
    include_text: bool,
    tally: &mut WalkTally,
    out: &mut Vec<JsonValue>,
) {
    let mut queue = std::collections::VecDeque::from([source.tree.root_node()]);
    while let Some(node) = queue.pop_front() {
        if node.kind() == args.node_type && tally.found() {
            let start = node.start_position();
            let end = node.end_position();
            let text = if include_text {
                JsonValue::String(
                    node.utf8_text(source.text.as_bytes())
                        .unwrap_or("")
                        .to_string(),
                )
            } else {
                JsonValue::Null
            };
            let mut entry = serde_json::Map::new();
            entry.insert("start_row".to_string(), JsonValue::from(start.row));
            entry.insert("start_col".to_string(), JsonValue::from(start.column));
            entry.insert("end_row".to_string(), JsonValue::from(end.row));
            entry.insert("end_col".to_string(), JsonValue::from(end.column));
            entry.insert("start_byte".to_string(), JsonValue::from(node.start_byte()));
            entry.insert("end_byte".to_string(), JsonValue::from(node.end_byte()));
            entry.insert("text".to_string(), text);
            if let Some(file) = source.file {
                entry.insert("file".to_string(), JsonValue::String(file.to_string()));
            }
            out.push(JsonValue::Object(entry));
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            queue.push_back(child);
        }
    }
}

pub(super) fn refs_logic(
    stores: &GrammarStores,
    args: &RefsArgs,
    cwd: &Path,
    stop: &CancelProbe,
) -> Result<JsonValue, ErrorRecord> {
    let resolved = resolve_fs_path(&args.path, cwd);
    let language = args.language.as_str();
    let limit = args.page.page_size(100);
    let page = args.page.page(100);
    let mut matches = Vec::new();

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
                refs_file(args, &parsed, tally, &mut matches);
            },
        );
        if matches!(outcome, WalkOutcome::Cancelled) {
            return Err(cancelled());
        }
        return Ok(serde_json::json!({
            "file": args.path,
            "language": language,
            "matches": matches,
            "truncated": tally.truncated,
            "total_matches": tally.total,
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
    refs_file(args, &parsed, &mut tally, &mut matches);
    let mut payload = serde_json::json!({
        "file": args.path,
        "language": language,
        "matches": matches,
        "truncated": tally.truncation(),
        "total_matches": tally.total,
    });
    if let Some(page) = page {
        payload["offset"] = JsonValue::from(page.offset);
        payload["limit"] = JsonValue::from(page.limit);
    }
    Ok(payload)
}

/// One file's identifier occurrences, appended to `out` while the cap allows.
fn refs_file(
    args: &RefsArgs,
    source: &SourceFile<'_>,
    tally: &mut WalkTally,
    out: &mut Vec<JsonValue>,
) {
    let mut queue = std::collections::VecDeque::from([source.tree.root_node()]);
    while let Some(node) = queue.pop_front() {
        let kind = node.kind();
        if (kind == "identifier" || kind == "type_identifier")
            && node.utf8_text(source.text.as_bytes()).ok() == Some(args.name.as_str())
            && tally.found()
        {
            let start = node.start_position();
            let end = node.end_position();
            let mut capture = serde_json::json!({
                "text": args.name,
                "start_row": start.row,
                "start_col": start.column,
                "end_row": end.row,
                "end_col": end.column,
                "start_byte": node.start_byte(),
                "end_byte": node.end_byte(),
            });
            if let Some(file) = source.file {
                capture["file"] = JsonValue::String(file.to_string());
            }
            out.push(serde_json::json!({
                "pattern_index": 0,
                "captures": {"name": capture},
            }));
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            queue.push_back(child);
        }
    }
}

pub(super) fn tree_logic(
    stores: &GrammarStores,
    args: &TreeArgs,
    cwd: &Path,
) -> Result<JsonValue, ErrorRecord> {
    let resolved = resolve_fs_path(&args.path, cwd);
    let language = args.language.as_str();
    if resolved.is_dir() {
        return Err(ErrorRecord::new(
            ToolErrorKind::InvalidArgs,
            format!(
                "{} is a directory; mode tree dumps one file. Use query, nodes, refs, outline, or definitions to walk a directory.",
                resolved.display()
            ),
        ));
    }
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
            .enumerate()
            .map(|(index, child)| {
                let rendered = node_to_sexp(child, source, max_depth, current_depth + 1);
                match node.field_name_for_child(index as u32) {
                    Some(field) => format!("{field}: {rendered}"),
                    None => rendered,
                }
            })
            .collect();
        format!("({kind} {})", child_strs.join(" "))
    }
}
