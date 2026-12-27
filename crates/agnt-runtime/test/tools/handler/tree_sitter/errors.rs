//! The `ast` tool's caller errors: which argument shape a mode needs, and what
//! stopped a file from being read.

use super::*;
use crate::tools::handler::ToolErrorKind;
use crate::tools::handler::builtin_tool::CancelProbe;
use agnt_kernel::bus::CancelTx;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

#[tokio::test]
async fn ast_tool_missing_required_arg_table() -> Result<()> {
    // -- Setup & Fixtures
    struct Case {
        name: &'static str,
        args: serde_json::Value,
        missing: &'static str,
        mode: Option<&'static str>,
    }

    let cases = vec![
        Case {
            name: "ast missing mode",
            args: serde_json::json!({"language": "rust"}),
            missing: "mode",
            mode: None,
        },
        Case {
            name: "ast mode query without query",
            args: serde_json::json!({"mode": "query", "language": "rust"}),
            missing: "query",
            mode: Some("query"),
        },
        Case {
            name: "ast mode nodes without node_type",
            args: serde_json::json!({"mode": "nodes", "language": "rust"}),
            missing: "node_type",
            mode: Some("nodes"),
        },
        Case {
            name: "ast mode refs without name",
            args: serde_json::json!({"mode": "refs", "language": "rust"}),
            missing: "name",
            mode: Some("refs"),
        },
        Case {
            name: "ast mode tree without language",
            args: serde_json::json!({"mode": "tree"}),
            missing: "language",
            mode: Some("tree"),
        },
        Case {
            name: "ast mode outline without language",
            args: serde_json::json!({"mode": "outline"}),
            missing: "language",
            mode: Some("outline"),
        },
        Case {
            name: "ast unknown mode",
            args: serde_json::json!({"mode": "bogus", "language": "rust"}),
            missing: "unknown variant",
            mode: None,
        },
    ];

    // -- Exec & Check
    for case in cases {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("main.rs");
        std::fs::write(&path, "fn main() {}")?;
        let mut args = case.args.clone();
        args["path"] = serde_json::json!(path.to_str().ok_or("temp path must be UTF-8")?);
        let stores = GrammarStores::default();

        let err = AstTool::run(
            &args,
            dir.path(),
            &CancelProbe::new(&CancelTx::new("test", 8)),
            &stores,
        )
        .err()
        .ok_or_else(|| format!("case '{}': the call must fail", case.name))?;
        assert_eq!(
            err.kind,
            ToolErrorKind::InvalidArgs,
            "case '{}': kind",
            case.name
        );
        assert!(
            err.message.contains(case.missing),
            "case '{}': the error must name '{}', got '{}'",
            case.name,
            case.missing,
            err.message
        );
        match case.mode {
            Some(mode) => assert!(
                err.message
                    .starts_with(&format!("Invalid ast arguments for mode '{mode}':")),
                "case '{}': the error must name mode '{mode}', got '{}'",
                case.name,
                err.message
            ),
            None => assert!(
                !err.message.contains("for mode"),
                "case '{}': an unnamed mode must not be named, got '{}'",
                case.name,
                err.message
            ),
        }
    }

    Ok(())
}

#[tokio::test]
async fn ast_tool_file_error_table() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let missing = dir.path().join("nonexistent.rs");
    let binary = dir.path().join("binary.rs");
    std::fs::write(&binary, [0xff, 0xfe, 0x00])?;

    let missing_io = std::fs::metadata(&missing)
        .err()
        .ok_or("a path that does not exist must fail metadata")?
        .to_string();
    let binary_io = std::fs::read_to_string(&binary)
        .err()
        .ok_or("a file that is not UTF-8 must fail the read")?
        .to_string();

    struct Case {
        name: &'static str,
        path: std::path::PathBuf,
        must_contain: Vec<String>,
        must_not_contain: &'static str,
    }

    let cases = vec![
        Case {
            name: "a path that does not exist names the path and carries the io error",
            path: missing.clone(),
            must_contain: vec![missing.display().to_string(), missing_io],
            must_not_contain: "File not found",
        },
        Case {
            name: "a file that is not UTF-8 carries the read error",
            path: binary.clone(),
            must_contain: vec![binary.display().to_string(), binary_io],
            must_not_contain: "File not found",
        },
    ];

    // -- Exec & Check
    let stores = GrammarStores::default();
    for case in cases {
        let args = serde_json::json!({
            "path": case.path.to_str().ok_or("temp path must be UTF-8")?,
            "language": "rust",
            "query": "(function_item)",
        });
        let err = AstQueryTool::run(
            &args,
            dir.path(),
            &CancelProbe::new(&CancelTx::new("test", 8)),
            &stores,
        )
        .err()
        .ok_or_else(|| format!("case '{}': the call must fail", case.name))?;
        assert_eq!(err.kind, ToolErrorKind::Other, "case '{}': kind", case.name);
        for fragment in &case.must_contain {
            assert!(
                err.message.contains(fragment),
                "case '{}': the error must carry '{fragment}', got '{}'",
                case.name,
                err.message
            );
        }
        assert!(
            !err.message.contains(case.must_not_contain),
            "case '{}': the error must not carry '{}', got '{}'",
            case.name,
            case.must_not_contain,
            err.message
        );
    }

    Ok(())
}
