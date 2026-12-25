//! ARCH-14: the nu engine crates stay inside their sanctioned adapter modules.
//!
//! A `nu-*` crate is a Nushell engine type. It may be named only in the modules
//! that own an engine: the gated scripting backend, the host Decls it registers,
//! the nu↔JSON converters, and the nu-plugin host adapter crate. Every other
//! module is engine-neutral, so naming one there makes the backend load-bearing
//! for the core.
//!
//! The rule reads one textual shape: the first segment of a crate path is a
//! `nu_` name and the path continues (`nu_protocol`, `nu_engine`, `nu_command`
//! and their siblings). A bare identifier is not a reference — a local function
//! named `nu_command` carries no `::` — and neither is a declaration name or a
//! string. A doc comment counts: a reference in prose is a reference.
//!
//! The walk reads `src/` and `test/` of every workspace crate. `src` is the
//! contract; `test` mirrors the gated modules and imports an engine today while
//! the gate does not exist yet. The allowlist is the whole statement of where an
//! engine may be named: there is no baseline row, so a new site fails the build
//! and the list grows only by review.

use std::collections::BTreeSet;

use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Attribute, Expr, Ident, Lit, Meta, Path, UseTree};

use crate::architecture::report::Violation;
use crate::architecture::sources::Workspace;

// region:    --- Functions

/// WHEN a module names a `nu_*` engine crate and the module is not on the
/// allowlist, THEN the assertion SHALL report the site and the crate.
///
/// The walk covers both trees of every workspace crate: the parsed `src` set and
/// the `test` tree beside it.
pub fn arch_14_nu_engine_boundary(ws: &Workspace) -> Vec<Violation> {
    let mut violations = Vec::new();
    for (label, _) in ws.sources() {
        let Some(file) = ws.rust_file(label) else {
            continue;
        };
        collect(label, &file, &mut violations);
    }
    for (label, text) in ws.test_sources().unwrap_or_default() {
        let Ok(file) = syn::parse_file(&text) else {
            continue;
        };
        collect(&label, &file, &mut violations);
    }
    violations
}

// endregion: --- Functions

// region:    --- Support

/// The assertion an engine crate named outside its adapter breaks.
const ASSERTION: &str = "ARCH-14";

/// The prefix every `nu-*` crate's Rust name carries.
const ENGINE_CRATE_PREFIX: &str = "nu_";

/// The crate whose whole tree is the nu-plugin host adapter.
const ADAPTER_CRATES: [&str; 1] = ["agnt-plugin/"];

/// The sanctioned engine modules, by the label prefix the loader gives a file:
/// a directory prefix admits every file under it, a file path admits one.
///
/// Twelve modules of `agnt-runtime`'s `src` tree (the gated backend's seven
/// files under the directory prefix, the four host Decl files, the edge
/// converter the adapter split left) and nine files of its `test` tree, which
/// mirror the gated modules until the feature gate moves them behind it. The
/// list never grows with an unpinned exception: a new entry is a review item.
const ALLOWED_PATHS: [&str; 15] = [
    "agnt-runtime/src/plugin/engine/",
    "agnt-runtime/src/plugin/host/mod.rs",
    "agnt-runtime/src/plugin/host/log.rs",
    "agnt-runtime/src/plugin/host/config.rs",
    "agnt-runtime/src/plugin/host/exec.rs",
    "agnt-runtime/src/plugin/json.rs",
    "agnt-runtime/test/plugin/host.rs",
    "agnt-runtime/test/plugin/host/display.rs",
    "agnt-runtime/test/plugin/host/config.rs",
    "agnt-runtime/test/plugin/host/exec.rs",
    "agnt-runtime/test/plugin/engine/cancel.rs",
    "agnt-runtime/test/plugin/engine/env.rs",
    "agnt-runtime/test/plugin/engine_integration.rs",
    "agnt-runtime/test/plugin/json.rs",
    "agnt-runtime/test/plugin/loader/tool_error.rs",
];

/// WHEN `label` is the adapter crate or an allowlisted module, THEN the file's
/// sites are sanctioned and nothing is reported.
fn allowed(label: &str) -> bool {
    ADAPTER_CRATES
        .iter()
        .chain(ALLOWED_PATHS.iter())
        .any(|allowed| label.starts_with(allowed))
}

/// Append `file`'s engine-crate sites to `violations`, unless its label is
/// sanctioned.
fn collect(label: &str, file: &syn::File, violations: &mut Vec<Violation>) {
    if allowed(label) {
        return;
    }
    let mut sites = Sites::default();
    sites.visit_file(file);
    for (line, detail) in sites.found {
        violations.push(Violation {
            assertion: ASSERTION,
            site: format!("{label}:{line}"),
            detail,
        });
    }
}

/// The engine crates one file's parsed tree names, each at its own line.
#[derive(Default)]
struct Sites {
    found: BTreeSet<(usize, String)>,
}

impl Sites {
    /// Record the engine crate `ident` names, when it names one.
    fn crate_ref(&mut self, ident: &Ident, line: usize) {
        let name = ident.to_string();
        if !is_engine_crate(&name) {
            return;
        }
        self.found
            .insert((line, format!("`{name}` is an engine crate")));
    }

    /// Record the engine crates a doc comment names: a reference in prose is a
    /// reference.
    fn doc(&mut self, attr: &Attribute) {
        let Some(text) = doc_text(attr) else {
            return;
        };
        let line = attr.span().start().line;
        for name in prose_crates(&text) {
            self.found
                .insert((line, format!("`{name}` is an engine crate")));
        }
    }
}

impl<'ast> Visit<'ast> for Sites {
    /// A use tree names the crate it roots at: an engine crate's `use` and its
    /// renamed form both reach it. A group member is a name, not a crate, so
    /// only the roots are read.
    fn visit_item_use(&mut self, node: &'ast syn::ItemUse) {
        for root in use_roots(&node.tree) {
            self.crate_ref(root, root.span().start().line);
        }
        visit::visit_item_use(self, node);
    }

    /// A path names an engine crate when its first segment is a `nu_` name and a
    /// `::` follows it: a single-segment path is a local name.
    fn visit_path(&mut self, node: &'ast Path) {
        let mut segments = node.segments.iter();
        if let Some(first) = segments.next()
            && segments.next().is_some()
        {
            self.crate_ref(&first.ident, first.ident.span().start().line);
        }
        visit::visit_path(self, node);
    }

    fn visit_attribute(&mut self, node: &'ast Attribute) {
        self.doc(node);
        visit::visit_attribute(self, node);
    }
}

/// Whether `name` is a `nu_*` engine crate's Rust name.
fn is_engine_crate(name: &str) -> bool {
    name.strip_prefix(ENGINE_CRATE_PREFIX)
        .is_some_and(|rest| !rest.is_empty())
}

/// The first segment each root of `tree` names, group members included.
fn use_roots(tree: &UseTree) -> Vec<&Ident> {
    match tree {
        UseTree::Path(use_path) => vec![&use_path.ident],
        UseTree::Name(name) => vec![&name.ident],
        UseTree::Rename(rename) => vec![&rename.ident],
        UseTree::Group(group) => group.items.iter().flat_map(use_roots).collect(),
        UseTree::Glob(_) => Vec::new(),
    }
}

/// The text a doc comment carries, when `attr` is one.
fn doc_text(attr: &Attribute) -> Option<String> {
    if !attr.path().is_ident("doc") {
        return None;
    }
    let Meta::NameValue(name_value) = &attr.meta else {
        return None;
    };
    let Expr::Lit(expr_lit) = &name_value.value else {
        return None;
    };
    let Lit::Str(literal) = &expr_lit.lit else {
        return None;
    };
    Some(literal.value())
}

/// Every engine crate `text` names as `nu_<word>::`.
fn prose_crates(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut index = 0;
    while index + ENGINE_CRATE_PREFIX.len() <= bytes.len() {
        let at_boundary = index == 0 || !is_word_byte(bytes[index - 1]);
        if at_boundary
            && &bytes[index..index + ENGINE_CRATE_PREFIX.len()] == ENGINE_CRATE_PREFIX.as_bytes()
        {
            let mut end = index + ENGINE_CRATE_PREFIX.len();
            while end < bytes.len() && is_word_byte(bytes[end]) {
                end += 1;
            }
            if end > index + ENGINE_CRATE_PREFIX.len() && bytes[end..].starts_with(b"::") {
                found.push(text[index..end].to_string());
            }
            index = end;
        } else {
            index += 1;
        }
    }
    found
}

/// Whether `byte` continues a Rust identifier.
fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

// endregion: --- Support
