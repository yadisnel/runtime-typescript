//! What each file of a project exports, also those that no entry point reaches, and the import that brings a name.

use std::path::{Component, Path, PathBuf};

use rt_lint::names::{export_name, str_text};
use rt_project::analysis::source_files;
use rtc_diag::{Edit, Origin, Span};
use rtc_swc::ast::{
    Decl, ExportSpecifier, ImportSpecifier, Module, ModuleDecl, ModuleItem, ObjectPatProp, Pat, VarDecl,
};
use rtc_syntax::ext::{ModuleKind, classify};
use rtc_syntax::parse::parse_file;

use crate::language::Checked;
use crate::names::Place;

/// A name that a module exports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Export {
    /// The name.
    pub name: String,
    /// Whether it is only a type.
    pub is_type: bool,
    /// The path of the file, after links.
    pub path: String,
}

fn of_pattern(pat: &Pat, out: &mut Vec<(String, bool)>) {
    match pat {
        Pat::Ident(ident) => out.push((ident.id.sym.to_string(), false)),
        Pat::Array(array) => array.elems.iter().flatten().for_each(|pat| of_pattern(pat, out)),
        Pat::Rest(rest) => of_pattern(&rest.arg, out),
        Pat::Assign(assign) => of_pattern(&assign.left, out),
        Pat::Object(object) => {
            for prop in &object.props {
                match prop {
                    ObjectPatProp::KeyValue(pair) => of_pattern(&pair.value, out),
                    ObjectPatProp::Assign(assign) => out.push((assign.key.id.sym.to_string(), false)),
                    ObjectPatProp::Rest(rest) => of_pattern(&rest.arg, out),
                }
            }
        }
        Pat::Expr(_) | Pat::Invalid(_) => {}
    }
}

fn of_variables(var: &VarDecl, out: &mut Vec<(String, bool)>) {
    var.decls.iter().for_each(|declarator| of_pattern(&declarator.name, out));
}

/// The names a module exports by itself, and whether each one is only a type.
#[must_use]
pub fn exported(module: &Module) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for item in &module.body {
        match item {
            ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => match &export.decl {
                Decl::Var(var) => of_variables(var, &mut out),
                Decl::Fn(function) => out.push((function.ident.sym.to_string(), false)),
                Decl::Class(class) => out.push((class.ident.sym.to_string(), false)),
                Decl::TsEnum(e) => out.push((e.id.sym.to_string(), false)),
                Decl::TsInterface(interface) => out.push((interface.id.sym.to_string(), true)),
                Decl::TsTypeAlias(alias) => out.push((alias.id.sym.to_string(), true)),
                Decl::Using(_) | Decl::TsModule(_) => {}
            },
            ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(export)) => {
                let names = export.specifiers.iter().filter_map(|specifier| match specifier {
                    ExportSpecifier::Named(named) => {
                        let name = export_name(named.exported.as_ref().unwrap_or(&named.orig));
                        Some((name.to_owned(), export.type_only || named.is_type_only))
                    }
                    _ => None,
                });
                out.extend(names.filter(|(name, _)| name != "default"));
            }
            _ => {}
        }
    }
    out
}

/// The names that the files of a project export.
#[must_use]
pub fn exports(project: &Checked) -> Vec<Export> {
    let mut found = Vec::new();
    let mut add = |module: &Module, path: &str| {
        let names = exported(module).into_iter();
        found.extend(names.map(|(name, is_type)| Export { name, is_type, path: path.to_owned() }));
    };
    let Some(analysis) = &project.analysis else { return found };
    for (file, source) in analysis.typed.iter().enumerate() {
        let own = project.sources[*source].origin == Origin::Project;
        if let Some(module) = analysis.checked.program.module(file).filter(|_| own) {
            add(&module.ast, &project.paths[*source]);
        }
    }
    let folder = project.folder().join("src");
    let mut files = Vec::new();
    source_files(&folder, Path::new(""), &mut files);
    for path in files.iter().map(|file| folder.join(file)) {
        let shown = path.to_string_lossy();
        if project.source(&shown).is_some() {
            continue;
        }
        let ModuleKind::Source(kind) = classify(&shown) else { continue };
        // A file that cannot be read or does not parse exports nothing that an import can bring.
        let module = project.read(&shown).and_then(|text| parse_file(&text, kind).program);
        if let Some(module) = module {
            add(&module, &shown);
        }
    }
    found
}

/// The path that an import of a file writes for another, without its extension: `./shapes`, `../lib/text`.
#[must_use]
pub fn specifier(from: &str, to: &str) -> Option<String> {
    let from: Vec<Component<'_>> = Path::new(from).parent()?.components().collect();
    let target = Path::new(to).with_extension("");
    let to: Vec<Component<'_>> = target.components().collect();
    let same = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let up = std::iter::repeat_n(Component::ParentDir, from.len() - same);
    let path: PathBuf = up.chain(to[same..].iter().copied()).collect();
    let path = path.to_str()?;
    Some(if path.starts_with("..") { path.to_owned() } else { format!("./{path}") })
}

/// The change that brings a name to a module: inside the import of the same file when there is one, or in a new import
/// after the last.
#[must_use]
pub fn import(module: &Module, source: usize, export: &Export, specifier: &str) -> Edit {
    let imports: Vec<_> = module
        .body
        .iter()
        .filter_map(|item| match item {
            ModuleItem::ModuleDecl(ModuleDecl::Import(import)) => Some(import),
            _ => None,
        })
        .collect();
    let at = |byte: u32, text: String| Edit { span: Span { file: source, start: byte, end: byte }, text };
    let word = if export.is_type { "type " } else { "" };
    let same = imports.iter().filter(|import| str_text(&import.src) == specifier && !import.type_only);
    let mut last = same.filter_map(|import| match import.specifiers.last()? {
        ImportSpecifier::Named(named) => Some(Place::of(source, named)),
        _ => None,
    });
    if let Some(last) = last.next_back() {
        return at(last.end, format!(", {word}{}", export.name));
    }
    let line = format!("import {{ {word}{} }} from \"{specifier}\";", export.name);
    match imports.last() {
        Some(last) => at(Place::of(source, *last).end, format!("\n{line}")),
        None => at(module.body.first().map_or(0, |item| Place::of(source, item).start), format!("{line}\n\n")),
    }
}

#[cfg(test)]
mod tests {
    use super::specifier;

    #[test]
    fn the_path_of_an_import_goes_from_the_folder_of_the_file() {
        let cases = [
            ("/app/src/main.ts", "/app/src/shapes.ts", "./shapes"),
            ("/app/src/main.ts", "/app/src/lib/text.ts", "./lib/text"),
            ("/app/src/routes/users.ts", "/app/src/lib/text.tsx", "../lib/text"),
            ("/app/src/a/b/c.ts", "/app/src/d.ts", "../../d"),
        ];
        for (from, to, want) in cases {
            assert_eq!(specifier(from, to).as_deref(), Some(want), "{from} {to}");
        }
    }
}
