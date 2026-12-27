//! The ignore-file cases: a `.gitignore` file applies outside a git repository,
//! and an ignore file that cannot be read never fails the call.

use super::*;

/// A `.gitignore` file outside a git repository hides the file it lists: the
/// walk needs no `.git` directory to honor it.
#[test]
fn glob_honors_a_gitignore_outside_a_repository() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    std::fs::write(dir.path().join("kept.rs"), "")?;
    std::fs::write(dir.path().join("ignored.rs"), "")?;
    std::fs::write(dir.path().join(".gitignore"), "ignored.rs\n")?;
    let args = glob_call(dir.path(), None)?;

    // -- Exec
    let (matches, _) = glob_answer(&args, dir.path())?;

    // -- Check
    assert_eq!(matches, vec!["kept.rs"], "matches");
    Ok(())
}

/// An ignore file the walk cannot read leaves it with no rules: the call answers
/// both files and no error. A directory named `.ignore` fails to read as a file
/// on every system, so the fixture needs no file permissions.
#[test]
fn glob_answers_both_files_when_the_ignore_file_does_not_read() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    std::fs::write(dir.path().join("kept.rs"), "")?;
    std::fs::write(dir.path().join("ignored.rs"), "")?;
    std::fs::create_dir(dir.path().join(".ignore"))?;
    let args = glob_call(dir.path(), None)?;

    // -- Exec
    let (matches, _) = glob_answer(&args, dir.path())?;

    // -- Check
    assert_eq!(matches, vec!["ignored.rs", "kept.rs"], "matches");
    Ok(())
}

/// `include_ignored` turns the ignore files off, so a `.gitignore` outside a git
/// repository hides nothing.
#[test]
fn glob_include_ignored_keeps_a_file_a_gitignore_hides() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    std::fs::write(dir.path().join("kept.rs"), "")?;
    std::fs::write(dir.path().join("ignored.rs"), "")?;
    std::fs::write(dir.path().join(".gitignore"), "ignored.rs\n")?;
    let mut args = glob_call(dir.path(), None)?;
    args["include_ignored"] = serde_json::json!(true);

    // -- Exec
    let (matches, _) = glob_answer(&args, dir.path())?;

    // -- Check
    assert_eq!(matches, vec!["ignored.rs", "kept.rs"], "matches");
    Ok(())
}
