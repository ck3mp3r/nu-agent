use super::*;
use crate::tools::handler::ToolErrorKind;
use agnt_kernel::bus::CancelTx;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn bounded_tree_cache_table() {
    // -- Setup & Fixtures
    #[derive(Clone)]
    enum Op {
        Insert(String, u32),
        Get(String),
    }

    struct Case {
        name: &'static str,
        ops: Vec<Op>,
        expected_len: usize,
        expected: Vec<(String, Option<u32>)>,
    }

    let fill: Vec<Op> = (0..TREE_CACHE_CAPACITY)
        .map(|i| Op::Insert(format!("file-{i}.rs"), i as u32))
        .collect();

    let mut evict_ops = fill.clone();
    evict_ops.push(Op::Insert(
        format!("file-{TREE_CACHE_CAPACITY}.rs"),
        TREE_CACHE_CAPACITY as u32,
    ));

    let mut lru_ops = fill.clone();
    lru_ops.push(Op::Get("file-0.rs".to_string()));
    lru_ops.push(Op::Insert("file-new.rs".to_string(), 999));

    let cases = vec![
        Case {
            name: "evicts the oldest entry when over capacity",
            ops: evict_ops,
            expected_len: TREE_CACHE_CAPACITY,
            expected: vec![
                ("file-0.rs".to_string(), None),
                (
                    format!("file-{TREE_CACHE_CAPACITY}.rs"),
                    Some(TREE_CACHE_CAPACITY as u32),
                ),
            ],
        },
        Case {
            name: "get refreshes the LRU order",
            ops: lru_ops,
            expected_len: TREE_CACHE_CAPACITY,
            expected: vec![
                ("file-1.rs".to_string(), None),
                ("file-0.rs".to_string(), Some(0)),
                ("file-new.rs".to_string(), Some(999)),
            ],
        },
    ];

    // -- Exec & Check
    for case in cases {
        let mut cache = BoundedTreeCache::<u32>::new();
        for op in &case.ops {
            match op {
                Op::Insert(path, value) => {
                    cache.insert(PathBuf::from(path), *value);
                }
                Op::Get(path) => {
                    cache.get(Path::new(path));
                }
            }
        }
        assert_eq!(
            cache.map.len(),
            case.expected_len,
            "case '{}': cache len",
            case.name
        );
        for (path, expected) in &case.expected {
            assert_eq!(
                cache.get(Path::new(path)),
                expected.as_ref(),
                "case '{}': cache entry for {path}",
                case.name
            );
        }
    }
}

#[test]
fn bounded_tree_cache_reinsert_refreshes_the_existing_entry() {
    // -- Setup & Fixtures
    let mut cache = BoundedTreeCache::<u32>::new();
    cache.insert(PathBuf::from("a.rs"), 1);
    cache.insert(PathBuf::from("b.rs"), 2);

    // -- Exec
    cache.insert(PathBuf::from("a.rs"), 10);

    // -- Check
    assert_eq!(cache.map.len(), 2, "a re-insert must not grow the cache");
    assert_eq!(cache.get(Path::new("a.rs")), Some(&10));
    assert_eq!(
        cache.order.len(),
        2,
        "a re-insert must not duplicate the LRU order"
    );
    assert_eq!(
        cache.order.back(),
        Some(&PathBuf::from("a.rs")),
        "a re-insert must move the entry to the most-recently-used end"
    );
}

#[tokio::test]
async fn ast_tool_missing_required_arg_table() -> Result<()> {
    // -- Setup & Fixtures
    let cases: Vec<(&str, serde_json::Value, &str)> = vec![
        (
            "ast missing mode",
            serde_json::json!({"language": "rust"}),
            "mode",
        ),
        (
            "ast mode query without query",
            serde_json::json!({"mode": "query", "language": "rust"}),
            "query",
        ),
        (
            "ast mode nodes without node_type",
            serde_json::json!({"mode": "nodes", "language": "rust"}),
            "node_type",
        ),
        (
            "ast mode refs without name",
            serde_json::json!({"mode": "refs", "language": "rust"}),
            "name",
        ),
        (
            "ast mode tree without language",
            serde_json::json!({"mode": "tree"}),
            "language",
        ),
        (
            "ast mode outline without language",
            serde_json::json!({"mode": "outline"}),
            "language",
        ),
        (
            "ast unknown mode",
            serde_json::json!({"mode": "bogus", "language": "rust"}),
            "unknown variant",
        ),
    ];

    // -- Exec & Check
    for (name, mut args, missing) in cases {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("main.rs");
        std::fs::write(&path, "fn main() {}")?;
        args["path"] = serde_json::json!(path.to_str().ok_or("temp path must be UTF-8")?);
        let stores = GrammarStores::default();

        let err = AstTool::run(&args, dir.path(), &CancelTx::new("test", 8), &stores)
            .await
            .unwrap_err();
        assert_eq!(err.kind, ToolErrorKind::InvalidArgs, "case '{name}': kind");
        assert!(
            err.message.contains(missing),
            "case '{name}': the error must name '{missing}', got '{}'",
            err.message
        );
    }

    Ok(())
}

#[tokio::test]
#[serial_test::serial]
async fn missing_config_returns_runtime_error() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("main.rs");
    std::fs::write(&path, "fn main() {}")?;
    // A language no grammar test loads, so a warm grammar cache still reports
    // the unknown language instead of parsing successfully.
    let args = serde_json::json!({ "path": path.to_str().ok_or("temp path must be UTF-8")?, "language": "cobol" });
    // Point TREE_SITTER_DIR at a nonexistent path so tree_sitter_config finds no
    // config regardless of the host's actual tree-sitter setup.
    let missing_dir = dir.path().join("nonexistent-tree-sitter-dir");
    let previous = std::env::var_os("TREE_SITTER_DIR");
    unsafe { std::env::set_var("TREE_SITTER_DIR", &missing_dir) };
    // Fresh stores have scanned nothing, so the missing config is what they
    // report: a cache another test already filled can no longer hide it.
    let stores = GrammarStores::default();
    let result = AstTreeTool::run(&args, dir.path(), &CancelTx::new("test", 8), &stores).await;
    match previous {
        Some(v) => unsafe { std::env::set_var("TREE_SITTER_DIR", v) },
        None => unsafe { std::env::remove_var("TREE_SITTER_DIR") },
    }
    let err = result.unwrap_err();
    match err.kind {
        ToolErrorKind::Other => assert!(
            err.message.contains("No tree-sitter config found"),
            "a cold grammar cache must report the missing config: {err:?}"
        ),
        ToolErrorKind::InvalidArgs => assert!(
            err.message.contains("No tree-sitter grammar found"),
            "a warm grammar cache must report the unknown language: {err:?}"
        ),
        other => panic!("unexpected error kind: {other:?}"),
    }

    Ok(())
}

// ── E2E tests with fixtures ────────────────────────────────────────────────

fn fixture_path(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("test/tools/handler/testdata")
        .join(name)
}

#[tokio::test]
async fn e2e_nonexistent_file_returns_runtime_error() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("nonexistent.rs");
    let args = serde_json::json!({ "path": path.to_str().ok_or("temp path must be UTF-8")?, "language": "rust", "query": "(function_item)" });
    let stores = GrammarStores::default();
    let err = AstQueryTool::run(&args, dir.path(), &CancelTx::new("test", 8), &stores)
        .await
        .unwrap_err();
    assert_eq!(err.kind, ToolErrorKind::Other);
    assert!(err.message.contains("File not found"));

    Ok(())
}

/// End-to-end AST tool behaviour. These cases need a real tree-sitter grammar
/// installation, so the whole table is `#[ignore]`d.
#[tokio::test]
#[ignore]
async fn ast_tools_end_to_end_table() -> Result<()> {
    // -- Setup & Fixtures
    enum Source {
        Inline(&'static str),
        Fixture(&'static str),
    }

    enum Expect {
        QueryNames(Vec<&'static str>),
        NodeType(&'static str),
        RefTexts(&'static str),
        TreeContains(Vec<&'static str>),
        OutlineTree(Vec<(&'static str, Option<&'static str>)>),
        SignatureContains(Vec<&'static str>),
        EmptyDefinitions,
    }

    struct Case {
        name: &'static str,
        source: Source,
        args: serde_json::Value,
        expect: Expect,
    }

    let cases = vec![
        Case {
            name: "mode query finds function names",
            source: Source::Inline("fn foo() {}\nfn bar() {}\n"),
            args: serde_json::json!({
                "mode": "query",
                "language": "rust",
                "query": "(function_item name: (identifier) @fn-name)"
            }),
            expect: Expect::QueryNames(vec!["foo", "bar"]),
        },
        Case {
            name: "mode nodes finds match arms",
            source: Source::Inline(
                "fn main() {\n    let x = 1;\n    match x {\n        1 => println!(\"one\"),\n        _ => println!(\"other\"),\n    }\n}\n",
            ),
            args: serde_json::json!({"mode": "nodes", "language": "rust", "node_type": "match_arm"}),
            expect: Expect::NodeType("match_arm"),
        },
        Case {
            name: "mode refs finds a symbol",
            source: Source::Inline("struct Foo {}\nfn main() {\n    let x: Foo = Foo;\n}\n"),
            args: serde_json::json!({"mode": "refs", "language": "rust", "name": "Foo"}),
            expect: Expect::RefTexts("Foo"),
        },
        Case {
            name: "mode tree returns sexp",
            source: Source::Inline("fn main() {}"),
            args: serde_json::json!({"mode": "tree", "language": "rust"}),
            expect: Expect::TreeContains(vec!["source_file", "function_item"]),
        },
        Case {
            name: "mode tree with max_depth 1 truncates",
            source: Source::Inline("fn main() {}"),
            args: serde_json::json!({"mode": "tree", "language": "rust", "max_depth": 1}),
            expect: Expect::TreeContains(vec!["..."]),
        },
        Case {
            name: "e2e mode query on sample.rs returns function matches",
            source: Source::Fixture("sample.rs"),
            args: serde_json::json!({
                "mode": "query",
                "language": "rust",
                "query": "(function_item name: (identifier) @fn-name)"
            }),
            expect: Expect::QueryNames(vec!["process", "main"]),
        },
        Case {
            name: "e2e mode nodes on sample.rs returns match arms",
            source: Source::Fixture("sample.rs"),
            args: serde_json::json!({"mode": "nodes", "language": "rust", "node_type": "match_arm"}),
            expect: Expect::NodeType("match_arm"),
        },
        Case {
            name: "e2e mode refs on sample.rs finds status occurrences",
            source: Source::Fixture("sample.rs"),
            args: serde_json::json!({"mode": "refs", "language": "rust", "name": "Status"}),
            expect: Expect::RefTexts("Status"),
        },
        Case {
            name: "e2e mode tree on sample.rs returns valid sexp",
            source: Source::Fixture("sample.rs"),
            args: serde_json::json!({"mode": "tree", "language": "rust"}),
            expect: Expect::TreeContains(vec!["source_file", "function_item", "struct_item"]),
        },
        Case {
            name: "e2e mode tree with max_depth 1 truncates",
            source: Source::Fixture("sample.rs"),
            args: serde_json::json!({"mode": "tree", "language": "rust", "max_depth": 1}),
            expect: Expect::TreeContains(vec!["..."]),
        },
        Case {
            name: "mode outline shows nested definitions",
            source: Source::Inline("mod outer {\n    fn inner() {}\n}\n\nfn top() {}\n"),
            args: serde_json::json!({"mode": "outline", "language": "rust"}),
            expect: Expect::OutlineTree(vec![("outer", Some("inner")), ("top", None)]),
        },
        Case {
            name: "mode outline returns an empty list for a file without definitions",
            source: Source::Inline("// a comment and nothing else\n"),
            args: serde_json::json!({"mode": "outline", "language": "rust"}),
            expect: Expect::EmptyDefinitions,
        },
        Case {
            name: "mode definitions returns an empty list for a file without definitions",
            source: Source::Inline("// a comment and nothing else\n"),
            args: serde_json::json!({"mode": "definitions", "language": "rust"}),
            expect: Expect::EmptyDefinitions,
        },
        Case {
            name: "e2e mode definitions on sample.rs returns signatures",
            source: Source::Fixture("sample.rs"),
            args: serde_json::json!({"mode": "definitions", "language": "rust"}),
            expect: Expect::SignatureContains(vec!["struct Config", "trait Handler", "fn main"]),
        },
    ];

    // -- Exec & Check
    let stores = GrammarStores::default();
    for case in cases {
        let dir = tempfile::tempdir()?;
        let path = match case.source {
            Source::Inline(source) => {
                let path = dir.path().join("main.rs");
                std::fs::write(&path, source)?;
                path
            }
            Source::Fixture(name) => fixture_path(name),
        };
        let cwd = path.parent().ok_or("source path must have a parent")?;
        let mut args = case.args.clone();
        args["path"] = serde_json::json!(path.to_str().ok_or("path must be UTF-8")?);

        let result = AstTool::run(&args, cwd, &CancelTx::new("test", 8), &stores)
            .await
            .map_err(|e| format!("{e:?}"))?;
        let json = result.as_json().cloned();
        let result = json.ok_or("the AST tool must answer with one JSON block")?;
        match &case.expect {
            Expect::QueryNames(names) => {
                let matches = result["matches"]
                    .as_array()
                    .ok_or("matches must be an array")?;
                assert!(
                    !matches.is_empty(),
                    "case '{}': matches must not be empty",
                    case.name
                );
                let found: Vec<String> = matches
                    .iter()
                    .filter_map(|m| m["captures"]["fn-name"]["text"].as_str().map(String::from))
                    .collect();
                for name in names {
                    assert!(
                        found.contains(&name.to_string()),
                        "case '{}': expected {name}, got {found:?}",
                        case.name
                    );
                }
            }
            Expect::NodeType(node_type) => {
                let nodes = result["nodes"].as_array().ok_or("nodes must be an array")?;
                assert!(
                    !nodes.is_empty(),
                    "case '{}': nodes must not be empty",
                    case.name
                );
                assert_eq!(
                    result["node_type"], *node_type,
                    "case '{}': node_type",
                    case.name
                );
            }
            Expect::RefTexts(expected) => {
                let matches = result["matches"]
                    .as_array()
                    .ok_or("matches must be an array")?;
                assert!(
                    !matches.is_empty(),
                    "case '{}': matches must not be empty",
                    case.name
                );
                let texts: Vec<String> = matches
                    .iter()
                    .filter_map(|m| m["captures"]["name"]["text"].as_str().map(String::from))
                    .collect();
                assert!(
                    texts.iter().all(|t| t == expected),
                    "case '{}': every capture must be {expected}, got {texts:?}",
                    case.name
                );
            }
            Expect::TreeContains(fragments) => {
                let tree = result["tree"].as_str().ok_or("tree must be a string")?;
                for fragment in fragments {
                    assert!(
                        tree.contains(fragment),
                        "case '{}': tree must contain {fragment}, got {tree}",
                        case.name
                    );
                }
            }
            Expect::OutlineTree(expected) => {
                let found = definitions_of(&result)?;
                let names: Vec<&str> = found.iter().filter_map(|d| d["name"].as_str()).collect();
                let wanted: Vec<&str> = expected.iter().map(|(name, _)| *name).collect();
                assert_eq!(names, wanted, "case '{}': outline order", case.name);
                for (entry, (name, child)) in found.iter().zip(expected) {
                    let children = entry["children"]
                        .as_array()
                        .ok_or("children must be an array")?;
                    let first = children.first().and_then(|c| c["name"].as_str());
                    assert_eq!(first, *child, "case '{}': children of {name}", case.name);
                }
            }
            Expect::SignatureContains(fragments) => {
                let signatures: Vec<&str> = definitions_of(&result)?
                    .iter()
                    .filter_map(|entry| entry["signature"].as_str())
                    .collect();
                for fragment in fragments {
                    let found = signatures.iter().any(|s| s.contains(fragment));
                    assert!(
                        found,
                        "case '{}': no signature has {fragment}: {signatures:?}",
                        case.name
                    );
                }
            }
            Expect::EmptyDefinitions => {
                let definitions = definitions_of(&result)?;
                assert!(
                    definitions.is_empty(),
                    "case '{}': {definitions:?}",
                    case.name
                );
                assert_eq!(result["total"], 0, "case '{}': total", case.name);
            }
        }
    }
    Ok(())
}

// -- Test Support

/// The definitions list of an AST result.
fn definitions_of(result: &serde_json::Value) -> Result<&Vec<serde_json::Value>> {
    result["definitions"]
        .as_array()
        .ok_or_else(|| "definitions must be an array".into())
}
