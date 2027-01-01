//! `lint::unused-export`: it needs every module of the project at once.

use std::collections::HashSet;

use rtc_diag::{Code, Diagnostic};
use rtc_swc::ast::{
    Callee, Decl, DefaultDecl, ExportSpecifier, Expr, ImportSpecifier, Lit, ModuleDecl, ModuleItem, TsType,
};
use rtc_swc::common::{Span, Spanned};

use crate::module::Module;
use crate::names::{export_name, str_text};

/// The names each module reads of another one: the file, and the name, or none for all of them.
type Uses<'a> = HashSet<(usize, Option<&'a str>)>;

/// The exports of the modules that no other one imports.
pub fn check(modules: &[Module<'_>], out: &mut Vec<Diagnostic>) {
    let mut uses: Uses<'_> = modules.iter().flat_map(uses).collect();
    through_stars(modules, &mut uses);
    for module in modules.iter().filter(|module| !module.file.entry && !module.is_declaration() && !module.is_written())
    {
        if uses.contains(&(module.file.file, None)) {
            continue;
        }
        for (name, span) in exports(module) {
            if !uses.contains(&(module.file.file, Some(name))) {
                let message = format!("no module imports `{name}`");
                out.push(module.finding(Code::LintUnusedExport, message, span, "exported here"));
            }
        }
    }
}

/// What a module imports or exports again from another one, `import("…")` included.
fn uses<'a>(module: &'a Module<'a>) -> Vec<(usize, Option<&'a str>)> {
    let target = |specifier: &str| module.file.imports.get(specifier).copied();
    let mut out = Vec::new();
    for item in &module.ast.body {
        let ModuleItem::ModuleDecl(decl) = item else { continue };
        match decl {
            ModuleDecl::Import(import) => {
                let Some(file) = target(str_text(&import.src)) else { continue };
                out.extend(import.specifiers.iter().map(|specifier| match specifier {
                    ImportSpecifier::Named(named) => {
                        (file, Some(named.imported.as_ref().map_or(&*named.local.sym, export_name)))
                    }
                    ImportSpecifier::Default(_) => (file, Some("default")),
                    ImportSpecifier::Namespace(_) => (file, None),
                }));
            }
            ModuleDecl::ExportNamed(export) => {
                let Some(file) = export.src.as_ref().and_then(|src| target(str_text(src))) else { continue };
                out.extend(export.specifiers.iter().map(|specifier| match specifier {
                    ExportSpecifier::Named(named) => (file, Some(export_name(&named.orig))),
                    ExportSpecifier::Default(_) => (file, Some("default")),
                    ExportSpecifier::Namespace(_) => (file, None),
                }));
            }
            _ => {}
        }
    }
    let dynamic = module.nodes.exprs.iter().filter_map(|expr| match expr {
        Expr::Call(call) if matches!(call.callee, Callee::Import(_)) => match call.args.first()?.expr.as_ref() {
            Expr::Lit(Lit::Str(src)) => target(str_text(src)),
            _ => None,
        },
        _ => None,
    });
    let types = module.nodes.types.iter().filter_map(|ty| match ty {
        TsType::TsImportType(import) => target(str_text(&import.arg)),
        _ => None,
    });
    out.extend(dynamic.chain(types).map(|file| (file, None)));
    out
}

/// The files a module gives again whole, with `export * from`.
fn stars<'a>(module: &'a Module<'a>) -> impl Iterator<Item = usize> + 'a {
    module.ast.body.iter().filter_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportAll(export)) => {
            module.file.imports.get(str_text(&export.src)).copied()
        }
        _ => None,
    })
}

/// Adds the uses that go through an `export *`: a name read of a module is read of those it gives again.
fn through_stars<'a>(modules: &'a [Module<'a>], uses: &mut Uses<'a>) {
    loop {
        let mut more = Vec::new();
        for module in modules {
            let own = module.file.file;
            for target in stars(module) {
                let read = uses.iter().filter(|(file, _)| *file == own).map(|(_, name)| (target, *name));
                more.extend(read);
                more.extend(module.file.entry.then_some((target, None)));
            }
        }
        let before = uses.len();
        uses.extend(more);
        if uses.len() == before {
            return;
        }
    }
}

/// The names a module exports, with where each one is written.
fn exports<'a>(module: &'a Module<'a>) -> Vec<(&'a str, Span)> {
    let mut out = Vec::new();
    for item in &module.ast.body {
        let ModuleItem::ModuleDecl(decl) = item else { continue };
        match decl {
            ModuleDecl::ExportDecl(export) => {
                let span = export.decl.span();
                let own = module.names.bindings.iter().filter(|binding| binding.scope == 0);
                let own = own.filter(|binding| span.lo <= binding.span.lo && binding.span.hi <= span.hi);
                if !matches!(export.decl, Decl::TsModule(_)) {
                    out.extend(own.map(|binding| (binding.name, binding.span)));
                }
            }
            ModuleDecl::ExportNamed(export) => out.extend(export.specifiers.iter().filter_map(|specifier| {
                let name = match specifier {
                    ExportSpecifier::Named(named) => named.exported.as_ref().unwrap_or(&named.orig),
                    ExportSpecifier::Namespace(all) => &all.name,
                    ExportSpecifier::Default(_) => return None,
                };
                Some((export_name(name), name.span()))
            })),
            ModuleDecl::ExportDefaultExpr(export) => out.push(("default", export.expr.span())),
            ModuleDecl::ExportDefaultDecl(export) => {
                let name = match &export.decl {
                    DefaultDecl::Class(class) => class.ident.as_ref().map(|ident| ident.span),
                    DefaultDecl::Fn(function) => function.ident.as_ref().map(|ident| ident.span),
                    DefaultDecl::TsInterfaceDecl(interface) => Some(interface.id.span),
                };
                out.push(("default", name.unwrap_or(export.span)));
            }
            _ => {}
        }
    }
    out.sort_by_key(|(name, span)| (*name, span.lo.0));
    out.dedup_by_key(|(name, _)| *name);
    out
}
