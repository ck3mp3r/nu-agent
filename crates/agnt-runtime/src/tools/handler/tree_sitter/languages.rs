//! The file-extension to tree-sitter language-name table.
//!
//! Tree-sitter supplies no grammar detection: `Parser::set_language` takes an
//! explicit `Language`, and the runtime loads a grammar by the name in its
//! `tree_sitter_{name}` symbol. A caller that knows only a file's extension
//! needs this map to name the grammar it means.

// region:    --- Types

/// One extension and the grammar that parses it.
struct ExtensionLanguage {
    /// The extension without its leading dot, as `Path::extension` reports it.
    extension: &'static str,
    /// The grammar name: the suffix of its `tree_sitter_{name}` symbol.
    language: &'static str,
}

// endregion: --- Types

// region:    --- Support

/// The extension table.
///
/// Every name is a grammar name the AST tools accept, because it becomes the
/// `tree_sitter_{name}` symbol suffix the loader looks for. `h` is absent: a
/// header is either C or C++, and one extension maps to exactly one grammar.
const EXTENSION_LANGUAGES: &[ExtensionLanguage] = &[
    ExtensionLanguage {
        extension: "rs",
        language: "rust",
    },
    ExtensionLanguage {
        extension: "go",
        language: "go",
    },
    ExtensionLanguage {
        extension: "py",
        language: "python",
    },
    ExtensionLanguage {
        extension: "js",
        language: "javascript",
    },
    ExtensionLanguage {
        extension: "mjs",
        language: "javascript",
    },
    ExtensionLanguage {
        extension: "cjs",
        language: "javascript",
    },
    ExtensionLanguage {
        extension: "ts",
        language: "typescript",
    },
    ExtensionLanguage {
        extension: "tsx",
        language: "tsx",
    },
    ExtensionLanguage {
        extension: "java",
        language: "java",
    },
    ExtensionLanguage {
        extension: "c",
        language: "c",
    },
    ExtensionLanguage {
        extension: "cpp",
        language: "cpp",
    },
    ExtensionLanguage {
        extension: "cc",
        language: "cpp",
    },
    ExtensionLanguage {
        extension: "cxx",
        language: "cpp",
    },
    ExtensionLanguage {
        extension: "hpp",
        language: "cpp",
    },
    ExtensionLanguage {
        extension: "nix",
        language: "nix",
    },
    ExtensionLanguage {
        extension: "kt",
        language: "kotlin",
    },
    ExtensionLanguage {
        extension: "json",
        language: "json",
    },
];

// endregion: --- Support

// region:    --- Functions

/// The grammar name `extension` selects, or `None` when the table has no row.
///
/// The lookup is pure: it reads the static table alone, never the file system,
/// the environment, or the grammar stores.
pub(crate) fn language_for_extension(extension: &str) -> Option<&'static str> {
    EXTENSION_LANGUAGES
        .iter()
        .find(|row| row.extension == extension)
        .map(|row| row.language)
}

// endregion: --- Functions
