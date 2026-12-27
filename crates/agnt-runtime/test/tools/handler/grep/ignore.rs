//! The ignore-file cases: a `.gitignore` file applies outside a git repository,
//! and an ignore file that cannot be read never fails the call.

use super::*;

/// A `.gitignore` file outside a git repository hides the file it lists: the
/// walk needs no `.git` directory to honor it.
#[test]
fn grep_honors_a_gitignore_outside_a_repository() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    std::fs::write(dir.path().join("kept.rs"), "needle\n")?;
    std::fs::write(dir.path().join("ignored.rs"), "needle\n")?;
    std::fs::write(dir.path().join(".gitignore"), "ignored.rs\n")?;

    // -- Exec
    let files = grep_files(dir.path(), false)?;

    // -- Check
    assert_eq!(files, vec!["kept.rs"], "files");
    Ok(())
}

/// An ignore file the walk cannot read leaves it with no rules: the call answers
/// both files and no error. A directory named `.ignore` fails to read as a file
/// on every system, so the fixture needs no file permissions.
#[test]
fn grep_answers_both_files_when_the_ignore_file_does_not_read() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    std::fs::write(dir.path().join("kept.rs"), "needle\n")?;
    std::fs::write(dir.path().join("ignored.rs"), "needle\n")?;
    std::fs::create_dir(dir.path().join(".ignore"))?;

    // -- Exec
    let files = grep_files(dir.path(), false)?;

    // -- Check
    assert_eq!(files, vec!["ignored.rs", "kept.rs"], "files");
    Ok(())
}

/// `include_ignored` turns the ignore files off, so a `.gitignore` outside a git
/// repository hides nothing.
#[test]
fn grep_include_ignored_keeps_a_file_a_gitignore_hides() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    std::fs::write(dir.path().join("kept.rs"), "needle\n")?;
    std::fs::write(dir.path().join("ignored.rs"), "needle\n")?;
    std::fs::write(dir.path().join(".gitignore"), "ignored.rs\n")?;

    // -- Exec
    let files = grep_files(dir.path(), true)?;

    // -- Check
    assert_eq!(files, vec!["ignored.rs", "kept.rs"], "files");
    Ok(())
}

// region:    --- Test Support

/// One `needle` search over `root` that names `include_ignored` outright, and
/// the sorted files its matches sit in.
fn grep_files(root: &std::path::Path, include_ignored: bool) -> Result<Vec<String>> {
    let args = serde_json::json!({
        "pattern": "needle",
        "path": root.to_str().ok_or("temp path must be UTF-8")?,
        "include_ignored": include_ignored,
    });
    let result = GrepTool::run(&args, root, &probe()).map_err(|e| format!("{e:?}"))?;
    let result = result
        .as_json()
        .ok_or("grep must answer with one JSON block")?;
    let mut files: Vec<String> = result["matches"]
        .as_array()
        .ok_or("matches must be an array")?
        .iter()
        .map(|hit| {
            hit["file"]
                .as_str()
                .ok_or("file must be a string")
                .map(str::to_owned)
        })
        .collect::<core::result::Result<_, _>>()?;
    files.sort();
    Ok(files)
}

// endregion: --- Test Support
