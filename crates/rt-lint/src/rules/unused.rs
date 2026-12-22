//! `lint::unused-variable` and `lint::unused-import`.

use rtc_diag::{Code, Diagnostic, Edit};
use rtc_swc::ast::{ImportDecl, ImportSpecifier, ModuleDecl, ModuleItem};
use rtc_swc::common::Span;

use crate::module::{Module, bounds, offset};
use crate::names::{Binding, Kind};

/// A name nobody reads.
pub fn variables(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    // A file of declarations tells what another place has.
    for binding in module.names.bindings.iter().filter(|_| !module.is_declaration()) {
        let kept = binding.open || binding.reads > 0 || binding.name.starts_with('_');
        if kept || is_before_a_read_one(module, binding) {
            continue;
        }
        let what = match binding.kind {
            Kind::Import { .. } => continue,
            Kind::Variable(_) => "variable",
            Kind::Parameter { .. } => "parameter",
            Kind::Caught => "error",
            Kind::Function => "function",
            Kind::Class => "class",
            Kind::Type => "type",
        };
        let message = format!("the {what} `{}` is never read", binding.name);
        out.push(module.finding(Code::LintUnusedVariable, message, binding.span, "nobody reads it"));
    }
}

/// Whether a parameter has to stay because a later one of its function is read.
fn is_before_a_read_one(module: &Module<'_>, binding: &Binding<'_>) -> bool {
    let Kind::Parameter { at, whole: true } = binding.kind else { return false };
    module.names.bindings.iter().filter(|other| other.scope == binding.scope).any(
        |other| matches!(other.kind, Kind::Parameter { at: later, .. } if later > at && (other.reads > 0 || other.open)),
    )
}

/// An import with names nobody uses.
pub fn imports(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    for item in &module.ast.body {
        if let ModuleItem::ModuleDecl(ModuleDecl::Import(import)) = item {
            out.extend(unused_names(module, import));
        }
    }
}

fn local(specifier: &ImportSpecifier) -> (&str, Span) {
    let local = match specifier {
        ImportSpecifier::Named(named) => &named.local,
        ImportSpecifier::Default(default) => &default.local,
        ImportSpecifier::Namespace(whole) => &whole.local,
    };
    (&local.sym, local.span)
}

fn unused_names(module: &Module<'_>, import: &ImportDecl) -> Option<Diagnostic> {
    let is_read = |specifier: &&ImportSpecifier| {
        let (_, span) = local(specifier);
        module.names.bindings.iter().any(|binding| binding.span == span && binding.reads > 0)
    };
    let (read, unused): (Vec<&ImportSpecifier>, Vec<_>) = import.specifiers.iter().partition(is_read);
    let (first, rest) = unused.split_first()?;
    let names: Vec<String> = unused.iter().map(|specifier| format!("`{}`", local(specifier).0)).collect();
    let verb = if rest.is_empty() { "is" } else { "are" };
    let message = format!("{} {verb} imported and never used", names.join(", "));
    let mut found = module.finding(Code::LintUnusedImport, message, local(first).1, "nobody uses it");
    for specifier in rest {
        found = found.label(module.place(local(specifier).1), "nor this one");
    }
    found.edits.extend(without(module, import, &read));
    Some(found)
}

/// The change that leaves an import with the names `read`; none when a comment is in the way.
fn without(module: &Module<'_>, import: &ImportDecl, read: &[&ImportSpecifier]) -> Option<Edit> {
    let (start, end) = bounds(import);
    if module.has_comment(start, end) {
        return None;
    }
    if read.is_empty() {
        let after = &module.file.text[end as usize..];
        let blank = after.len() - after.trim_start_matches([' ', '\t']).len();
        let line =
            after[blank..].strip_prefix("\r\n").map(|_| 2).or_else(|| after[blank..].strip_prefix('\n').map(|_| 1));
        let removed = u32::try_from(blank + line.unwrap_or(0)).unwrap_or(0);
        return Some(module.edit(start, end + removed, ""));
    }
    let written = |specifier: &ImportSpecifier| {
        let span = match specifier {
            ImportSpecifier::Named(named) => named.span,
            ImportSpecifier::Default(default) => default.span,
            ImportSpecifier::Namespace(whole) => whole.span,
        };
        module.slice(offset(span.lo), offset(span.hi))
    };
    let (named, whole): (Vec<&ImportSpecifier>, Vec<_>) =
        read.iter().partition(|specifier| matches!(specifier, ImportSpecifier::Named(_)));
    let mut parts: Vec<String> = whole.into_iter().map(|specifier| written(specifier).to_owned()).collect();
    if !named.is_empty() {
        let braced: Vec<&str> = named.into_iter().map(written).collect();
        parts.push(format!("{{ {} }}", braced.join(", ")));
    }
    let word = if import.type_only { "import type" } else { "import" };
    let clause = format!("{word} {} from ", parts.join(", "));
    Some(module.edit(start, offset(import.src.span.lo), clause))
}
