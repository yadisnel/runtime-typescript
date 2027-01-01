//! The calls of `asset`: each one names a file of the folder `assets/` of the project. What an import of that file
//! gives takes the place of the path in the tree of the module, whose text stays as it is.

use rtc_swc::ast::{
    Callee, Expr, Ident, ImportDecl, ImportSpecifier, Lit, Module, ModuleDecl, ModuleExportName, ModuleItem,
};
use rtc_swc::common::{Span, Spanned, SyntaxContext};
use rtc_syntax::parse::{Diagnostic, FileKind, parse_file};
use rtc_syntax::walk_mut::change_expressions;

use crate::codes::{ASSET_PATH, NOT_FOUND};
use crate::graph::offset;
use crate::provider::SourceProvider;
use crate::rules::{ResolveError, Root, Target, TargetKind};
use crate::specifier::contain;

const LIBRARY: &str = "rt:ui";
const FUNCTION: &str = "asset";
/// The folder as the modules of these files have it, which are not those of an `import` of the same files: that of an
/// image has its sizes, and this one its address only.
const FOLDER: &str = "assets/./";
/// How the specifier of such an import begins.
const SCHEME: &str = "asset:";

/// Whether the module at `path` is of a file that a call of `asset` names, which is served as it is.
#[must_use]
pub fn is_named(path: &str) -> bool {
    path.starts_with(FOLDER)
}

/// The text that `expr` is.
fn text(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Lit(Lit::Str(text)) => Some(text.value.to_string_lossy().into_owned()),
        Expr::Tpl(template) if template.exprs.is_empty() => {
            Some(template.quasis.first()?.cooked.as_ref()?.to_string_lossy().into_owned())
        }
        _ => None,
    }
}

/// The names that the imports of `program` give the function.
fn names(program: &Module) -> Vec<String> {
    let imports = program.body.iter().filter_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::Import(import)) if import.src.value.as_str() == Some(LIBRARY) => {
            Some(import)
        }
        _ => None,
    });
    let of_function = |specifier: &ImportSpecifier| {
        let ImportSpecifier::Named(named) = specifier else { return None };
        let is_function = match &named.imported {
            None => *named.local.sym == *FUNCTION,
            Some(ModuleExportName::Ident(name)) => *name.sym == *FUNCTION,
            Some(ModuleExportName::Str(name)) => name.value.as_str() == Some(FUNCTION),
        };
        is_function.then(|| named.local.sym.to_string())
    };
    imports.flat_map(|import| &import.specifiers).filter_map(of_function).collect()
}

/// Whether `path` is that of a file inside the folder, written in the one way that it has.
fn is_inside(path: &str) -> bool {
    path.split('/').all(|part| !matches!(part, "" | "." | "..") && !part.contains(['\\', '\0']))
}

/// The place of a call of one of the `names` with one thing between its parentheses.
fn given<'a>(expr: &'a mut Expr, names: &[String]) -> Option<&'a mut Expr> {
    let Expr::Call(call) = expr else { return None };
    let Callee::Expr(callee) = &call.callee else { return None };
    let is_function = matches!(&**callee, Expr::Ident(name) if names.iter().any(|own| **own == *name.sym));
    match &mut call.args[..] {
        [one] if is_function && one.spread.is_none() => Some(&mut one.expr),
        _ => None,
    }
}

/// Puts what an import gives in the place of the path of each call of `asset` in `program`, the module with the text
/// `source`: what is wrong with the paths, and where each of the others starts.
pub(crate) fn imported(program: &mut Module, source: &[u8]) -> (Vec<Diagnostic>, Vec<u32>) {
    let (names, mut wrong, mut imports) = (names(program), Vec::new(), Vec::new());
    if names.is_empty() {
        return (wrong, Vec::new());
    }
    let has = |name: &str| source.windows(name.len()).any(|part| part == name.as_bytes());
    let mut fresh = (0_u32..).map(|number| format!("${number}")).filter(|name| !has(name));
    change_expressions(program, &mut |expr| {
        let Some(given) = given(expr, &names) else { return };
        let span = given.span();
        let path = text(given).filter(|path| is_inside(path));
        if let Some((path, name)) = path.zip(fresh.next()) {
            let sym = name.as_str().into();
            *given = Expr::Ident(Ident { span, ctxt: SyntaxContext::default(), sym, optional: false });
            imports.push((name, path, span));
        } else {
            let message = "`asset` takes the path of a file in the folder `assets/`, written in the call".to_owned();
            wrong.push(Diagnostic { code: ASSET_PATH, message, start: offset(span.lo), end: offset(span.hi) });
        }
    });
    let starts = imports.iter().map(|(_, _, span)| offset(span.lo)).collect();
    program.body.extend(imports.into_iter().filter_map(|(name, path, span)| import(&name, &path, span)));
    (wrong, starts)
}

/// The import of the file at `path` as `name`, in the place of the path in the program.
fn import(name: &str, path: &str, given: Span) -> Option<ModuleItem> {
    let text = format!("import {name} from \"{SCHEME}\";");
    let mut program = parse_file(text.as_bytes(), FileKind::Ts).program?;
    let ModuleItem::ModuleDecl(ModuleDecl::Import(import)) = program.body.pop()? else { return None };
    let ImportDecl { mut specifiers, mut src, .. } = import;
    (src.span, src.value, src.raw) = (given, format!("{SCHEME}{path}").into(), None);
    if let Some(ImportSpecifier::Default(default)) = specifiers.first_mut() {
        (default.span, default.local.span) = (given, given);
    }
    Some(ModuleItem::ModuleDecl(ModuleDecl::Import(ImportDecl { span: given, specifiers, src, ..import })))
}

/// What the import `specifier` leads to, when it is one of a call of `asset` in a module of `root`, whose folder is
/// `folder`.
pub(crate) fn resolved(
    provider: &dyn SourceProvider,
    (root, folder): (&Root, &str),
    specifier: &str,
) -> Option<Result<Target, ResolveError>> {
    let file = specifier.strip_prefix(SCHEME)?;
    let (parent, name) =
        file.rsplit_once('/').map_or(("assets".to_owned(), file), |(parent, name)| (format!("assets/{parent}"), name));
    let entries = provider.entries(&format!("{folder}/{parent}")).unwrap_or_default();
    if !entries.iter().any(|entry| entry.name == name && !entry.dir) {
        return Some(Err(ResolveError::new(NOT_FOUND, format!("`assets/{file}` does not exist"))));
    }
    // The file is served to anybody, so a link does not take it from outside, as in an `import`.
    let named = format!("assets/{file}");
    let found = contain(provider, folder, &named, &format!("{folder}/{named}"), TargetKind::Asset);
    Some(found.map(|_| Target { root: root.clone(), path: format!("{FOLDER}{file}"), kind: TargetKind::Asset }))
}
