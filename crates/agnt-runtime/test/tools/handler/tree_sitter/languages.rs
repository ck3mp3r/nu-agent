//! The extension to language map: every starter grammar, and the unknown case.

use super::languages::language_for_extension;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn language_for_extension_table() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        ("rs", "rust"),
        ("go", "go"),
        ("py", "python"),
        ("js", "javascript"),
        ("mjs", "javascript"),
        ("cjs", "javascript"),
        ("ts", "typescript"),
        ("tsx", "tsx"),
        ("java", "java"),
        ("c", "c"),
        ("cpp", "cpp"),
        ("cc", "cpp"),
        ("cxx", "cpp"),
        ("hpp", "cpp"),
        ("nix", "nix"),
        ("kt", "kotlin"),
        ("json", "json"),
    ];

    // -- Exec & Check
    for (extension, language) in cases {
        assert_eq!(
            language_for_extension(extension),
            Some(language),
            "case '{extension}': the table must name '{language}'"
        );
    }
    Ok(())
}

#[test]
fn language_for_extension_unknown_is_none() -> Result<()> {
    // -- Setup & Fixtures
    let cases = ["", "h", "txt"];

    // -- Exec & Check
    for extension in cases {
        assert_eq!(
            language_for_extension(extension),
            None,
            "case '{extension}': an unmapped extension must select no grammar"
        );
    }
    Ok(())
}
