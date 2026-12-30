//! What a module exports once the exports that it takes from others are followed.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

use rt_lint::names::{export_name, str_text};
use rt_lsp::outline::What;
use rtc_swc::ast::{ExportSpecifier, ImportSpecifier, Module, ModuleDecl, ModuleExportName, ModuleItem};
use rtc_syntax::ext::{ModuleKind, classify};
use rtc_syntax::parse::parse_file;

use crate::declared::{Declared, declarations};

/// A module that is read.
pub(crate) struct Parsed {
    pub text: String,
    module: Module,
}

/// Something that a module exports.
#[derive(Clone, Debug)]
pub(crate) enum Exported {
    /// A declaration of a file, by the name that it has there.
    Here { file: PathBuf, own: String, declared: Box<Declared> },
    /// Everything that a module exports, under a name.
    Group(Vec<(String, Self)>),
    /// A name of a module that is not of the project.
    Outside { module: String, own: String },
}

impl Exported {
    /// Whether it is only a type.
    fn is_type(&self) -> bool {
        matches!(self, Self::Here { declared, .. } if matches!(declared.what, What::Interface | What::Alias))
    }
}

/// The files of a project, each read once.
pub(crate) struct Reader {
    files: HashMap<PathBuf, Option<Rc<Parsed>>>,
    /// Whether the declarations that nothing can import are of the documentation too.
    is_private: bool,
}

/// How many modules an export goes through at most.
const MAX_DEPTH: usize = 64;

impl Reader {
    /// One that gives also what nothing can import when `is_private`.
    pub fn new(is_private: bool) -> Self {
        Self { files: HashMap::new(), is_private }
    }

    /// The module of a file; none when it is no module or does not parse.
    pub fn read(&mut self, file: &Path) -> Option<Rc<Parsed>> {
        if let Some(read) = self.files.get(file) {
            return read.clone();
        }
        let read = parsed(file).map(Rc::new);
        self.files.insert(file.to_owned(), read.clone());
        read
    }

    /// What the module of a file exports, by its names, in the order of the text.
    pub fn exports(&mut self, file: &Path) -> Vec<(String, Exported)> {
        self.exports_at(file, 0)
    }

    fn exports_at(&mut self, file: &Path, depth: usize) -> Vec<(String, Exported)> {
        let Some(parsed) = self.read(file).filter(|_| depth < MAX_DEPTH) else { return Vec::new() };
        let own = declarations(&parsed.text, &parsed.module, self.is_private && depth == 0);
        let mut found: Vec<(u32, String, Exported)> = own
            .into_iter()
            .map(|declared| {
                let (start, name) = (declared.start, declared.name.clone());
                (start, name.clone(), Exported::Here { file: file.to_owned(), own: name, declared: Box::new(declared) })
            })
            .collect();
        for item in &parsed.module.body {
            let ModuleItem::ModuleDecl(item) = item else { continue };
            let start = rt_lsp::names::Place::of(0, item).start;
            let taken = self.taken(file, &parsed.module, item, depth);
            found.extend(taken.into_iter().map(|(name, exported)| (start, name, exported)));
        }
        found.sort_by_key(|(start, ..)| *start);
        let mut out: Vec<(String, Exported)> = Vec::new();
        for (_, name, exported) in found {
            // A type and a value may have the same name, and an import of it brings the two.
            if !out.iter().any(|(known, other)| *known == name && other.is_type() == exported.is_type()) {
                out.push((name, exported));
            }
        }
        out
    }

    /// What a statement exports of other modules.
    fn taken(&mut self, file: &Path, module: &Module, item: &ModuleDecl, depth: usize) -> Vec<(String, Exported)> {
        match item {
            ModuleDecl::ExportAll(all) => {
                let from = str_text(&all.src);
                inside(file, from).map_or_else(Vec::new, |target| self.exports_at(&target, depth + 1))
            }
            ModuleDecl::ExportNamed(export) => {
                let one = |specifier: &ExportSpecifier| {
                    let (own, outside) = match specifier {
                        ExportSpecifier::Namespace(all) => (None, export_name(&all.name)),
                        ExportSpecifier::Named(named) => {
                            let own = export_name(&named.orig);
                            (Some(own), named.exported.as_ref().map_or(own, export_name))
                        }
                        ExportSpecifier::Default(_) => return None,
                    };
                    let (from, own) = match &export.src {
                        Some(from) => (str_text(from), own),
                        // `import { a } from "./b"; export { a };`
                        None => imported(module, own?)?,
                    };
                    let own = own.map(str::to_owned);
                    let all = self.of(file, from, own.as_deref(), depth).into_iter();
                    Some(all.map(|exported| (outside.to_owned(), exported)).collect::<Vec<_>>())
                };
                export.specifiers.iter().filter_map(one).flatten().collect()
            }
            _ => Vec::new(),
        }
    }

    /// What `file` calls `name` in what a class or an interface of it extends.
    pub fn parent(&mut self, file: &Path, name: &str) -> Option<(PathBuf, Declared)> {
        let parsed = self.read(file)?;
        let found = match imported(&parsed.module, name) {
            Some((from, own)) => self.of(file, from, Some(own?), 0),
            None => self.exports(file).into_iter().filter(|(own, _)| own == name).map(|(_, one)| one).collect(),
        };
        found.into_iter().find_map(|exported| match exported {
            Exported::Here { file, declared, .. } => Some((file, *declared)),
            _ => None,
        })
    }

    /// The export `own` of the module that `file` calls `from`, or all of them. A type and a value may share a name.
    fn of(&mut self, file: &Path, from: &str, own: Option<&str>, depth: usize) -> Vec<Exported> {
        let Some(target) = inside(file, from) else {
            return vec![Exported::Outside { module: from.to_owned(), own: own.unwrap_or("*").to_owned() }];
        };
        let exports = self.exports_at(&target, depth + 1);
        match own {
            None => vec![Exported::Group(exports)],
            Some(own) => exports.into_iter().filter(|(name, _)| name == own).map(|(_, one)| one).collect(),
        }
    }
}

fn parsed(file: &Path) -> Option<Parsed> {
    let ModuleKind::Source(kind) = classify(&file.to_string_lossy()) else { return None };
    let text = String::from_utf8(std::fs::read(file).ok()?).ok()?;
    let text = text.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(text);
    let module = parse_file(text.as_bytes(), kind).program?;
    Some(Parsed { text, module })
}

/// The import that brings `name` to a module: what it calls the other module, and the name there.
fn imported<'m>(module: &'m Module, name: &str) -> Option<(&'m str, Option<&'m str>)> {
    module.body.iter().find_map(|item| {
        let ModuleItem::ModuleDecl(ModuleDecl::Import(import)) = item else { return None };
        import.specifiers.iter().find_map(|specifier| match specifier {
            ImportSpecifier::Named(named) if *named.local.sym == *name => {
                let own = named.imported.as_ref().map_or(&*named.local.sym, |own: &ModuleExportName| export_name(own));
                Some((str_text(&import.src), Some(own)))
            }
            ImportSpecifier::Namespace(all) if *all.local.sym == *name => Some((str_text(&import.src), None)),
            _ => None,
        })
    })
}

/// The file of a relative import, as the compiler finds it (006); none for a module of another package.
fn inside(file: &Path, from: &str) -> Option<PathBuf> {
    if !from.starts_with("./") && !from.starts_with("../") {
        return None;
    }
    let whole = plain(&file.parent()?.join(from));
    let ends = ["", ".ts", ".tsx", "/index.ts", "/index.tsx"];
    ends.iter().map(|end| PathBuf::from(format!("{}{end}", whole.display()))).find(|path| path.is_file())
}

/// A path without its `.` and its `..`.
fn plain(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            part => out.push(part),
        }
    }
    out
}
