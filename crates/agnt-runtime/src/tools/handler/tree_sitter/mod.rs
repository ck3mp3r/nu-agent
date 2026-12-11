// region:    --- Modules

mod args;
mod face;
mod grammar;
pub(crate) mod languages;
mod logic;
mod page;
mod tools;
mod walk;

pub use grammar::GrammarStores;
pub use tools::{AstNodesTool, AstQueryTool, AstRefsTool, AstTreeTool};
pub(crate) use tools::{AstTool, GrammarTool};

// endregion: --- Modules

// region:    --- Tests

// The test tree reaches these through `use super::*`, the way it reached them
// when this module was one file.
#[cfg(test)]
use grammar::{BoundedTreeCache, TREE_CACHE_CAPACITY, find_compiled_library};
#[cfg(test)]
use std::path::{Path, PathBuf};

#[cfg(test)]
#[path = "../../../../test/tools/handler/tree_sitter.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../test/tools/handler/tree_sitter/errors.rs"]
mod error_tests;

#[cfg(test)]
#[path = "../../../../test/tools/handler/tree_sitter/languages.rs"]
mod language_tests;

#[cfg(test)]
#[path = "../../../../test/tools/handler/tree_sitter/walk.rs"]
mod walk_tests;

#[cfg(test)]
#[path = "../../../../test/tools/handler/tree_sitter/face.rs"]
mod face_tests;

#[cfg(test)]
#[path = "../../../../test/tools/handler/tree_sitter_grammar/mod.rs"]
mod grammar_tests;

// endregion: --- Tests
