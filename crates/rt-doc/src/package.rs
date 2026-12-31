//! The documentation of a project: its modules with what each one exports.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use rt_lsp::names::Units;
use rt_lsp::outline::{Declaration, What};
use rt_lsp::types::declared_type;
use rt_project::analysis::{Analysis, analyse, source_files};
use rt_project::disk::Disk;
use rt_project::pool::Threads;
use rt_project::project::Project;

use crate::comment::{Comment, for_readers};
use crate::declared::{Declared, documented};
use crate::inherited::{Named, inherited, named};
use crate::reader::{Exported, Reader};

/// The modules of the standard library that no program imports: those that the compiler does.
const OF_COMPILER: &str = "./lang/";
/// The folder of the standard library with the web standards: its names are in every module, and nobody imports it.
const OF_WEB: &str = "web";
/// What ends the names that the standard library keeps for itself.
const OWN: char = '$';
/// The ends of the names of the files with tests and benchmarks.
const NOT_API: [&str; 4] = [".test.ts", ".test.tsx", ".bench.ts", ".bench.tsx"];

/// The documentation of a project.
#[derive(Clone, Debug)]
pub struct Package {
    /// Its name.
    pub name: String,
    /// Its version.
    pub version: String,
    /// What the manifest says that it is.
    pub description: String,
    /// Its modules, in the order of their names.
    pub modules: Vec<ModuleDoc>,
    /// What the comments lack or say wrong, each with its place.
    pub warnings: Vec<String>,
}

/// A module that a program can import.
#[derive(Clone, Debug)]
pub struct ModuleDoc {
    /// What an import writes; the path of the file for a project that is no package.
    pub name: String,
    /// Its file, in the project.
    pub path: String,
    /// What the comment at its start says.
    pub text: String,
    /// What it exports, in the order of its text.
    pub items: Vec<Item>,
}

/// Something that a module exports.
#[derive(Clone, Debug)]
pub struct Item {
    /// Its name; that of what is inside of another has the name of it before, with a dot.
    pub name: String,
    /// What it is; nothing for a name of another package.
    pub what: Option<What>,
    /// Its declaration.
    pub signature: String,
    /// What its comment says.
    pub comment: Comment,
    /// What can be used of it from outside.
    pub members: Vec<Self>,
    /// The module that has its documentation, when it is another one.
    pub from: Option<String>,
}

impl Item {
    /// What it is, in a word; none for a name of another package.
    #[must_use]
    pub fn kind(&self) -> Option<&'static str> {
        self.what.map(|what| what.word().trim_matches(['(', ')']))
    }

    /// Whether it is only a type.
    fn is_type(&self) -> bool {
        matches!(self.what, Some(What::Interface | What::Alias))
    }

    /// Its name without that of what it is inside of.
    #[must_use]
    pub fn own_name(&self) -> &str {
        // The name of a member such as `[Symbol.iterator]` has a dot of its own.
        let own = self.name.rfind(".[").or_else(|| self.name.rfind('.'));
        own.map_or(&self.name, |dot| &self.name[dot + 1..])
    }
}

impl Package {
    /// The documentation of a project; with `is_private`, also that of what is not exported or is `@internal`.
    #[must_use]
    pub fn of(project: &Project, is_private: bool) -> Self {
        let text = |key: &str| project.manifest.text(key).to_owned();
        let mut gather = Gather {
            project,
            checker: Checker { project, analysis: OnceCell::new() },
            reader: Reader::new(is_private),
            origins: HashMap::new(),
            named: Named::new(),
            globals: rtc_types::web_names().collect(),
            is_private,
            warnings: Vec::new(),
        };
        let mut files = files(project);
        files.retain(|(_, path)| gather.is_told(&project.folder.join(path)));
        gather.origins = files.iter().map(|(name, path)| (project.folder.join(path), name.clone())).collect();
        gather.named = named(&mut gather.reader, gather.origins.keys());
        let modules = files.into_iter().filter_map(|(name, path)| gather.module(name, path)).collect();
        let (name, version) = (text("package.name"), text("package.version"));
        Self { name, version, description: text("package.description"), modules, warnings: gather.warnings }
    }

    /// The module that has the documentation of a type or of a value, for the links; none when two modules have one.
    #[must_use]
    pub fn place_of(&self, name: &str, near: &ModuleDoc) -> Option<&ModuleDoc> {
        let has = |module: &&ModuleDoc| module.items.iter().any(|item| item.name == name && item.from.is_none());
        if has(&near) {
            return self.modules.iter().find(|module| module.name == near.name);
        }
        let mut all = self.modules.iter().filter(has);
        all.next().filter(|_| all.next().is_none())
    }
}

/// The modules of a project, each with what an import writes and its file: those that it exports as a package or, when
/// it is an application, all those of `src/`.
fn files(project: &Project) -> Vec<(String, String)> {
    let mut exports = project.exports();
    if exports.is_empty() && project.folder.join("src/mod.ts").is_file() {
        exports.insert(".".to_owned(), "src/mod.ts".to_owned());
    }
    let (is_library, package) = (project.is_library(), project.manifest.text("package.name"));
    let named = |(name, path): (String, String)| {
        let inside = name.strip_prefix("./");
        let name = match inside {
            Some(inside) if is_library => format!("rt:{inside}"),
            Some(inside) => format!("{package}/{inside}"),
            None => package.to_owned(),
        };
        (name, path)
    };
    if !exports.is_empty() {
        let is_shown = |(name, _): &(String, String)| !(is_library && name.starts_with(OF_COMPILER));
        return exports.into_iter().filter(is_shown).map(named).collect();
    }
    let mut files = Vec::new();
    source_files(&project.folder.join("src"), Path::new("src"), &mut files);
    files.retain(|path| !NOT_API.iter().any(|end| path.ends_with(end)));
    files.sort();
    files.into_iter().map(|path| (path.clone(), path)).collect()
}

struct Gather<'p> {
    project: &'p Project,
    checker: Checker<'p>,
    reader: Reader,
    /// The modules of the documentation, by their files.
    origins: HashMap<PathBuf, String>,
    /// What the modules of the documentation export.
    named: Named,
    /// The names that the web standards give to every module.
    globals: HashSet<&'static str>,
    is_private: bool,
    warnings: Vec<String>,
}

impl Gather<'_> {
    /// Whether a module is for those who use the project.
    fn is_told(&mut self, file: &Path) -> bool {
        let Some(read) = self.reader.read(file) else { return true };
        self.is_private || !Comment::of(&opening(&read.text)).is_internal
    }

    /// Whether a program can name what a module of the project declares, by an import or without one.
    fn has_name(&self, file: &Path, name: &str) -> bool {
        let is_of_web = self.project.is_library() && file.starts_with(self.project.folder.join(OF_WEB));
        !is_of_web || self.globals.contains(name)
    }

    /// Whether a declaration is only for the project itself.
    fn is_internal(&mut self, file: &Path, declared: &Declared) -> bool {
        let is_kept = self.project.is_library() && declared.name.ends_with(OWN);
        !self.is_private && (is_kept || self.said(file, declared).is_internal)
    }

    /// The comment of a declaration.
    fn said(&mut self, file: &Path, declared: &Declared) -> Comment {
        let read = self.reader.read(file);
        let said = read.and_then(|read| rtc_syntax::docs::documentation(&read.text, declared.start));
        Comment::of(&said.unwrap_or_default())
    }

    fn module(&mut self, name: String, path: String) -> Option<ModuleDoc> {
        let file = self.project.folder.join(&path);
        let text = opening(&self.reader.read(&file)?.text);
        let text = if self.project.is_library() { for_readers(&text, &name) } else { text };
        let mut items = Vec::new();
        for (exported_name, exported) in self.reader.exports(&file) {
            self.add(&file, exported_name, exported, &mut items);
        }
        let items = together(items);
        // A file that exports nothing, as the start of an application, has no page.
        (!items.is_empty()).then_some(ModuleDoc { name, path, text, items })
    }

    fn add(&mut self, module: &Path, name: String, exported: Exported, out: &mut Vec<Item>) {
        match exported {
            Exported::Group(all) => {
                for (inside, exported) in all {
                    self.add(module, format!("{name}.{inside}"), exported, out);
                }
            }
            Exported::Outside { module, own } => {
                let signature = format!("export {{ {own} }} from \"{module}\"");
                let comment = Comment::default();
                out.push(Item { name, what: None, signature, comment, members: Vec::new(), from: Some(module) });
            }
            Exported::Here { file, own, declared } => {
                let is_hidden = !self.is_private && !self.has_name(module, &own);
                if is_hidden || self.is_internal(&file, &declared) {
                    return;
                }
                let is_there = file != module && own == name && self.has_name(&file, &own);
                let from = self.origins.get(&file).filter(|_| is_there).cloned();
                let mut item = self.item(&file, name, &declared, from.is_none());
                let own = declared.members.iter().map(|one| (file.clone(), one.clone()));
                let all: Vec<_> = own.chain(inherited(&mut self.reader, &self.named, &file, &declared)).collect();
                for (file, one) in all {
                    if !self.is_internal(&file, &one) {
                        item.members.push(self.member(&file, &item.name, &one));
                    }
                }
                item.from = from;
                out.push(item);
            }
        }
    }

    fn item(&mut self, file: &Path, name: String, declared: &Declared, is_told: bool) -> Item {
        let comment = self.comment(file, &name, declared, is_told);
        let known = declared.untyped.as_ref().and_then(|untyped| self.checker.signature(file, untyped));
        let signature = known.unwrap_or_else(|| declared.signature.clone());
        Item { name, what: Some(declared.what), signature, comment, members: Vec::new(), from: None }
    }

    /// A member of a class or of an interface, whose comment may be missing.
    fn member(&mut self, file: &Path, owner: &str, declared: &Declared) -> Item {
        let name = format!("{owner}.{}", declared.name);
        let is_told = !declared.doc.is_empty();
        self.item(file, name, declared, is_told)
    }

    /// What the comment of a declaration says; what is wrong with it is told once, at its module.
    fn comment(&mut self, file: &Path, name: &str, declared: &Declared, is_told: bool) -> Comment {
        let Some(read) = self.reader.read(file) else { return Comment::default() };
        let said = rtc_syntax::docs::documentation(&read.text, declared.start).unwrap_or_default();
        let comment = Comment::of(&said);
        if is_told {
            let line = read.text.get(..declared.start as usize).map_or(1, |before| before.matches('\n').count() + 1);
            let path = file.strip_prefix(&self.project.folder).unwrap_or(file).display();
            let mut warn = |what: String| self.warnings.push(format!("{path}:{line}: {what}"));
            if said.is_empty() {
                warn(format!("`{name}` has no documentation"));
            }
            for (tag, _) in &comment.others {
                warn(format!("the comment of `{name}` has a tag that TSDoc does not have: `@{tag}`"));
            }
        }
        comment
    }
}

/// The items of a module with each type and the value that has its name as one, which is what an import brings.
fn together(items: Vec<Item>) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::new();
    for item in items {
        let Some(first) = out.iter_mut().find(|one| one.name == item.name) else {
            out.push(item);
            continue;
        };
        first.what = if first.is_type() { item.what } else { first.what };
        first.signature = format!(
            "{}
{}",
            first.signature, item.signature
        );
        first.members.extend(item.members);
        if first.comment.examples.is_empty() {
            first.comment.examples = item.comment.examples;
        }
    }
    out
}

/// What the comment at the start of a module says of it: one with `//`, or one of documentation with `@module`.
fn opening(text: &str) -> String {
    let lines = text.lines().skip_while(|line| line.trim().is_empty());
    let said: Vec<&str> =
        lines.map_while(|line| line.strip_prefix("//")).map(|line| line.trim_start_matches(['/', ' '])).collect();
    if !said.is_empty() {
        return said.join("\n");
    }
    let Some(end) = text.trim_start().strip_prefix("/**").and_then(|_| text.find("*/")) else { return String::new() };
    let whole = documented(text, u32::try_from(end + "*/".len()).unwrap_or(u32::MAX)).0;
    let is_of_module = ["@module", "@packageDocumentation"].iter().any(|tag| whole.contains(tag));
    if is_of_module { Comment::of(&whole).text } else { String::new() }
}

/// The checker, which works only when a type is not written.
struct Checker<'p> {
    project: &'p Project,
    analysis: OnceCell<Option<Analysis>>,
}

impl Checker<'_> {
    /// A declaration of a file with the type that the checker gives it.
    fn signature(&self, file: &Path, declaration: &Declaration) -> Option<String> {
        let folder =
            if self.project.is_library() { self.project.folder.clone() } else { self.project.folder.join("src") };
        let check = || analyse(self.project, &[folder], Threads::of(None), &Disk).ok();
        let analysis = self.analysis.get_or_init(check).as_ref()?;
        let path = file.strip_prefix(&self.project.folder).ok()?.to_str()?;
        let mut sources = analysis.graph.modules.iter();
        let source = sources.position(|module| module.path == path)?;
        let units = Units::of(analysis);
        let ty = declared_type(analysis, units.0.get(&source)?, declaration.place.start)?;
        Some(rt_lsp::handlers::hover::line(declaration, Some(&analysis.checked.program.types.display(ty))))
    }
}
