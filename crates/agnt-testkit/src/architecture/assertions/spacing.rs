//! ARCH-13: the surfaces carry the transcript's rows and never the decision of
//! where a row sits.
//!
//! The scan reads **full source**, not a crate's public API. The spacing rules
//! are `pub(crate)` or private — `TranscriptManager::between`, `::closing`,
//! `::trailing`, `Spacer::bare` — so the ARCH-2 walk, which reads `pub` items and
//! `pub` signatures, could never see one. The invariant governs every code site a
//! surface carries, so this checker parses every file under the two surfaces'
//! `src/` trees and matches parsed names, never lines.
//!
//! The ban is symbol-exact and confined to the positions a rule is produced or
//! carried: a declaration name, a use-tree leaf, a path's final segment, a
//! method-call name, a call position's last path segment, a struct literal, and
//! the `Spacer::…` constructor path. Never a bare identifier, a let-pattern
//! binding, a field name, a string or a comment. A stem ban (`gap`, `spacing`,
//! `spacer` as a substring) would fire on the permitted `paint_spacer`.
//!
//! What the surfaces keep, and therefore what is never a term: the held
//! `TranscriptManager`, the planner's `plan`/`plan_heights`, `FramePlan` and the
//! `PlannedItem` rows it carries, `RowIR`, `RowRect`, `RowContext`, `RowHead`, the
//! bare `Spacer` type name in a read position, and the encoders (`encode_row`,
//! `paint_spacer`, `padding_line`, `origin_below`). A surface reads the rows a
//! plan carries and encodes them; it does not decide that a row goes there, so
//! only a rule's production and a spacer's construction are sites.
//!
//! Two limits are stated rather than covered. A name a macro expands to is not in
//! the parsed tree, so it is unmeasured. A `Spacer` method call (`spacer.row()`)
//! names no type, so the term is the qualified constructor path (`Spacer::row`),
//! which is how the row maker is reached.

use syn::visit::{self, Visit};
use syn::{Expr, ExprCall, ExprMethodCall, ExprStruct, Ident, ImplItem, Item, Path};

use crate::architecture::report::Violation;
use crate::architecture::sources::Workspace;

// region:    --- Functions

/// WHEN `agnt-tui` or `agnt-tty` names a transcript-spacing rule or constructs a
/// spacer, THEN the surface SHALL hold no spacing logic and the assertion SHALL
/// report the site.
///
/// The rule names are the manager's own (`between`, `closing`, `trailing`) and
/// the interim seam's (`prompt_spacing`, `echo_spacing`, `EchoRows`); the
/// constructions are the `Spacer` type's. A definition of either seam name is a
/// site too: the drawer's half of the seam was a definition, and a surface that
/// defines one carries the logic in full.
///
/// The rule names are matched in call position only. They are ordinary English
/// words, and rule production is a call, not a word.
pub fn arch_13_surface_spacing_purity(ws: &Workspace) -> Vec<Violation> {
    let mut violations = Vec::new();
    for (label, _) in ws.sources() {
        if !SURFACE_PREFIXES
            .iter()
            .any(|prefix| label.starts_with(prefix))
        {
            continue;
        }
        let Some(file) = ws.rust_file(label) else {
            continue;
        };
        let mut sites = Sites::default();
        sites.visit_file(&file);
        for (line, detail) in sites.found {
            violations.push(Violation {
                assertion: ASSERTION,
                site: format!("{label}:{line}"),
                detail,
            });
        }
    }
    violations
}

// endregion: --- Functions

// region:    --- Support

/// The assertion a spacing site in a surface breaks.
const ASSERTION: &str = "ARCH-13";

/// The two surfaces, by the label prefix the loader gives their sources.
const SURFACE_PREFIXES: [&str; 2] = ["agnt-tui/src/", "agnt-tty/src/"];

/// The interim seam's names and the seam's data carrier, banned in every position
/// a name is read from.
const SEAM_NAMES: [&str; 3] = ["prompt_spacing", "echo_spacing", "EchoRows"];

/// The manager's rule names, banned in call position only.
const RULE_NAMES: [&str; 3] = ["between", "closing", "trailing"];

/// The spacer type a surface must never construct.
const SPACER: &str = "Spacer";

/// The spacer's constructors and its row maker.
const SPACER_CONSTRUCTORS: [&str; 3] = ["bare", "bleeding", "row"];

/// The spacing names one file's parsed tree carries.
#[derive(Default)]
struct Sites {
    found: Vec<(usize, String)>,
}

impl Sites {
    /// Record `ident` when it is one of the seam's names.
    fn name(&mut self, ident: &Ident) {
        let name = ident.to_string();
        if !SEAM_NAMES.contains(&name.as_str()) {
            return;
        }
        self.found
            .push((ident.span().start().line, format!("surface names `{name}`")));
    }

    /// Record `ident` when it is one of the manager's rule names.
    fn rule(&mut self, ident: &Ident) {
        let name = ident.to_string();
        if !RULE_NAMES.contains(&name.as_str()) {
            return;
        }
        self.found
            .push((ident.span().start().line, format!("surface calls `{name}`")));
    }

    /// Record the `Spacer::…` constructor a call position names.
    fn spacer_constructor(&mut self, path: &Path) {
        let mut segments = path.segments.iter().rev();
        let (Some(member), Some(owner)) = (segments.next(), segments.next()) else {
            return;
        };
        let member_name = member.ident.to_string();
        if owner.ident == SPACER && SPACER_CONSTRUCTORS.contains(&member_name.as_str()) {
            self.found.push((
                member.ident.span().start().line,
                format!("surface constructs `{SPACER}::{member_name}`"),
            ));
        }
    }

    /// Record the `Spacer` a struct literal names.
    fn spacer_literal(&mut self, node: &ExprStruct) {
        let Some(last) = node.path.segments.last() else {
            return;
        };
        if last.ident != SPACER {
            return;
        }
        self.found.push((
            last.ident.span().start().line,
            format!("surface constructs a `{SPACER}`"),
        ));
    }
}

impl<'ast> Visit<'ast> for Sites {
    fn visit_item(&mut self, node: &'ast Item) {
        if let Some(ident) = declared_name(node) {
            self.name(ident);
        }
        visit::visit_item(self, node);
    }

    fn visit_impl_item(&mut self, node: &'ast ImplItem) {
        if let ImplItem::Fn(item) = node {
            self.name(&item.sig.ident);
        }
        visit::visit_impl_item(self, node);
    }

    fn visit_use_tree(&mut self, node: &'ast syn::UseTree) {
        match node {
            syn::UseTree::Name(name) => self.name(&name.ident),
            syn::UseTree::Rename(rename) => self.name(&rename.ident),
            _ => {}
        }
        visit::visit_use_tree(self, node);
    }

    fn visit_path(&mut self, node: &'ast Path) {
        if let Some(last) = node.segments.last() {
            self.name(&last.ident);
        }
        visit::visit_path(self, node);
    }

    fn visit_expr_method_call(&mut self, node: &'ast ExprMethodCall) {
        self.name(&node.method);
        self.rule(&node.method);
        visit::visit_expr_method_call(self, node);
    }

    fn visit_expr_call(&mut self, node: &'ast ExprCall) {
        if let Expr::Path(func) = &*node.func {
            if let Some(last) = func.path.segments.last() {
                self.rule(&last.ident);
            }
            self.spacer_constructor(&func.path);
        }
        visit::visit_expr_call(self, node);
    }

    fn visit_expr_struct(&mut self, node: &'ast ExprStruct) {
        self.spacer_literal(node);
        visit::visit_expr_struct(self, node);
    }
}

/// The name a declaration carries, when the declaration names one.
fn declared_name(item: &Item) -> Option<&Ident> {
    match item {
        Item::Fn(item) => Some(&item.sig.ident),
        Item::Struct(item) => Some(&item.ident),
        Item::Enum(item) => Some(&item.ident),
        Item::Union(item) => Some(&item.ident),
        Item::Type(item) => Some(&item.ident),
        Item::Trait(item) => Some(&item.ident),
        Item::Const(item) => Some(&item.ident),
        Item::Static(item) => Some(&item.ident),
        _ => None,
    }
}

// endregion: --- Support
