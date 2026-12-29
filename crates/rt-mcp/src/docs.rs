//! The documentation of what a program can use (`rt_docs`): what the project exports, the modules of the toolchain and
//! what needs no import. The declarations are read as they are written, and the checker is asked only for
//! the types that a declaration leaves out.

use std::cell::OnceCell;
use std::path::{Path, PathBuf};

use rt_json_core::Value;
use rt_lsp::message::object;
use rt_lsp::names::Units;
use rt_lsp::outline::Declaration;
use rt_lsp::types::declared_type;
use rt_project::analysis::{Analysis, analyse, source_files};
use rt_project::disk::Disk;
use rt_project::pool::Threads;
use rt_project::project::Project;
use rt_project::templates::RT_ENV;
use rtc_resolve::provider::SourceProvider as _;
use rtc_swc::ast::{ExportDecl, Module, ModuleDecl, ModuleItem, Stmt};
use rtc_swc::common::Spanned as _;
use rtc_syntax::docs::documentation;
use rtc_syntax::ext::{ModuleKind, classify};
use rtc_syntax::parse::{FileKind, parse_file};

use crate::declared::{Declared, module as declared_in};
use crate::library;
use crate::project::{Host, why};

/// The name of what needs no import.
const GLOBAL: &str = "global";

/// The classes of the errors, which the checker has as a module.
const ERRORS: &str = include_str!("../../rtc-types/data/errors.ts");

/// The folders of `std/` that hold no module of `rt:`.
const NOT_MODULES: [&str; 2] = ["lang", "rtx"];

/// Why there is nothing to search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unfound {
    /// No module has that name.
    Module,
    /// The project cannot be read.
    Project(String),
}

/// A module that is read.
struct Read {
    /// What an import writes, the path of a file of the project, or `global`.
    name: String,
    /// Its file, when the checker can be asked about it.
    file: Option<PathBuf>,
    symbols: Vec<Declared>,
}

/// The symbols that a query finds, the nearest first, `most` at most.
///
/// # Errors
///
/// When the module does not exist or the project cannot be read.
pub fn search(host: &Host, query: &str, module: Option<&str>, most: usize) -> Result<Value, Unfound> {
    let project = host.project().map_err(|error| Unfound::Project(why(&error)))?;
    let mut modules = of_project(&project);
    modules.extend(of_toolchain(&host.toolchain));
    modules.push(globals());
    if let Some(name) = module {
        modules.retain(|read| read.name == name);
        if modules.is_empty() {
            return Err(Unfound::Module);
        }
    }
    let all = modules.iter().flat_map(|read| read.symbols.iter().map(move |symbol| (read, symbol)));
    let mut found: Vec<_> = all.filter_map(|(read, symbol)| Some((distance(query, symbol)?, read, symbol))).collect();
    found.sort_by_key(|(distance, ..)| *distance);
    found.truncate(most);
    let checker = Checker { project: &project, analysis: OnceCell::new() };
    let shown = found.into_iter().map(|(_, read, symbol)| shown(&checker, read, symbol));
    Ok(object([("symbols", Value::Array(shown.collect()))]))
}

/// How far a symbol is from a query; none when it has nothing of it.
fn distance(query: &str, symbol: &Declared) -> Option<u8> {
    let query = query.trim().to_lowercase();
    let name = symbol.name.to_lowercase();
    if query.is_empty() || name == query || name.rsplit('.').next() == Some(query.as_str()) {
        return Some(0);
    }
    if name.contains(&query) {
        return Some(1);
    }
    let text = format!("{name} {}", symbol.doc.to_lowercase());
    query.split_whitespace().all(|word| text.contains(word)).then_some(2)
}

fn shown(checker: &Checker<'_>, read: &Read, symbol: &Declared) -> Value {
    let inferred = || checker.signature(read.file.as_deref()?, symbol.untyped.as_ref()?);
    let signature = inferred().unwrap_or_else(|| symbol.signature.clone());
    let members = [
        ("module", read.name.as_str().into()),
        ("name", symbol.name.as_str().into()),
        ("signature", signature.into()),
        ("doc", symbol.doc.as_str().into()),
    ];
    object(members.into_iter().chain(symbol.example.as_ref().map(|example| ("example", example.as_str().into()))))
}

/// The checker, which works only when a type is not written.
struct Checker<'p> {
    project: &'p Project,
    analysis: OnceCell<Option<Analysis>>,
}

impl Checker<'_> {
    /// A declaration of a file with the type that the checker gives it.
    fn signature(&self, file: &Path, declaration: &Declaration) -> Option<String> {
        let folders = [self.project.folder.join("src")];
        let check = || analyse(self.project, &folders, Threads::of(None), &Disk).ok();
        let analysis = self.analysis.get_or_init(check).as_ref()?;
        let path = file.strip_prefix(&self.project.folder).ok()?.to_str()?;
        let source = analysis.graph.entries.iter().find(|id| analysis.graph.modules[**id].path == path)?;
        let units = Units::of(analysis);
        let ty = declared_type(analysis, units.0.get(source)?, declaration.place.start)?;
        let shown = analysis.checked.program.types.display(ty);
        Some(rt_lsp::handlers::hover::line(declaration, Some(&shown)))
    }
}

/// The modules under `src/`, each by its path in the project.
fn of_project(project: &Project) -> Vec<Read> {
    let mut files = Vec::new();
    source_files(&project.folder.join("src"), Path::new("src"), &mut files);
    let one = |path: String| {
        let file = project.folder.join(&path);
        let symbols = symbols(&file)?;
        Some(Read { name: path, file: Some(file), symbols })
    };
    files.into_iter().filter_map(one).collect()
}

/// The modules `rt:*` of the toolchain.
fn of_toolchain(toolchain: &Path) -> Vec<Read> {
    let std = toolchain.join("std");
    let list = |folder: &Path| Disk.entries(&folder.to_string_lossy()).unwrap_or_default();
    let modules = list(&std).into_iter().filter(|entry| entry.dir && !NOT_MODULES.contains(&entry.name.as_str()));
    let files = modules.flat_map(|module| {
        let folder = std.join(&module.name);
        let files = list(&folder).into_iter().filter(|entry| !entry.dir);
        files.filter_map(move |entry| {
            let sub = entry.name.strip_suffix(".ts")?;
            let name = if sub == "mod" { module.name.clone() } else { format!("{}/{sub}", module.name) };
            Some((format!("rt:{name}"), folder.join(&entry.name)))
        })
    });
    files.filter_map(|(name, path)| Some(Read { name, file: None, symbols: symbols(&path)? })).collect()
}

/// What the module of a file exports; none for a file that is not a module or does not parse.
fn symbols(file: &Path) -> Option<Vec<Declared>> {
    let ModuleKind::Source(kind @ (FileKind::Ts | FileKind::Tsx)) = classify(&file.to_string_lossy()) else {
        return None;
    };
    let text = String::from_utf8(std::fs::read(file).ok()?).ok()?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    Some(declared_in(text, &parse_file(text.as_bytes(), kind).program?))
}

/// The library, the classes of the errors and the declarations of `rt-env.d.ts`.
fn globals() -> Read {
    let mut found = library::symbols();
    if let Some(module) = parse_file(ERRORS.as_bytes(), FileKind::Ts).program {
        found.extend(declared_in(ERRORS, &module));
    }
    if let Some(module) = parse_file(RT_ENV.as_bytes(), FileKind::Dts).program {
        found.extend(declared_in(RT_ENV, &exporting(&module)));
    }
    Read { name: GLOBAL.to_owned(), file: None, symbols: found }
}

/// A file of declarations as a module that exports each one.
fn exporting(module: &Module) -> Module {
    let exported = |item: &ModuleItem| match item {
        ModuleItem::Stmt(Stmt::Decl(decl)) => {
            ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(ExportDecl { span: decl.span(), decl: decl.clone() }))
        }
        other => other.clone(),
    };
    Module { body: module.body.iter().map(exported).collect(), ..module.clone() }
}

/// The documentation before a byte, and the example inside it.
pub(crate) fn documented(text: &str, start: u32) -> (String, Option<String>) {
    const EXAMPLE: &str = "@example";
    let said = documentation(text, start).unwrap_or_default();
    let Some((before, rest)) = said.split_once(EXAMPLE) else { return (said, None) };
    let ends = rest.match_indices("\n@").next().map_or(rest.len(), |(at, _)| at);
    let (example, after) = rest.split_at(ends);
    let doc = format!("{}{after}", before.trim_end());
    (doc.trim().to_owned(), Some(example.trim().to_owned()).filter(|example| !example.is_empty()))
}
