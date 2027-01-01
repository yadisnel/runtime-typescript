//! The projects of the open documents, each checked with the text the editor has.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use rt_json_core::Value;
use rt_names::MANIFEST_FILE;
use rt_project::analysis::{Analysis, is_typescript};
use rt_project::disk::Changed;
use rt_project::linted::{alone, linted};
use rt_project::pool::{Threads, deep};
use rt_project::project::{Project, ProjectError};
use rtc_diag::{Diagnostic, Edit, Report, Severity, Source};
use rtc_resolve::entries::Entry;
use rtc_resolve::routes::Route;
use rtc_resolve::rules::Root;

use crate::handlers;
use crate::links::Links;
use crate::message::object;
use crate::names::{Index, Units};
use crate::notes::Notes;
use crate::overlay::{Document, Overlay};
use crate::server::{Found, Language, Published, Refusal};
use crate::uri;

/// The files that a check reads: the code and what it imports, and every file beside the code.
const WATCHED: [&str; 2] = ["**/*.{ts,tsx,toml,lock,json,css,sql,md,mdx,yaml,yml}", "**/{src,assets}/**"];
/// Folders with files that rt or other tools write. Those whose name starts with a point are left out too.
const WRITTEN: [&str; 3] = ["target", "dist", "node_modules"];
/// What `rt check` writes of the native code of a project, which is imported.
const DECLARED: &str = "/.rt/types/";

/// The open documents that a project is checked with, by their path after links: its own, and those of the other projects,
/// which may be packages that it imports.
type Open = BTreeMap<String, Document>;

/// How much of a project is checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scope<'a> {
    /// Every module that an entry point or an open document reaches.
    Whole,
    /// The file of a path and the modules that it reaches.
    File(&'a str),
}

/// A project as it was the last time it was checked, whole or only one file of it.
#[derive(Debug)]
pub struct Checked {
    manifest: PathBuf,
    /// The documents it was checked with.
    open: Open,
    /// The files the diagnostics point into.
    pub sources: Vec<Source>,
    /// The path of each of them, after links.
    pub paths: Vec<String>,
    /// What was found.
    pub report: Report,
    /// The modules and the program; none when a manifest is wrong.
    pub analysis: Option<Analysis>,
    /// The entry points of the project.
    pub entries: Vec<Entry>,
    /// What keeps it from being checked.
    note: Option<String>,
    /// Whether every module of the project is here.
    is_whole: bool,
    /// The names of its modules, gathered the first time something asks for them.
    names: OnceLock<Index>,
    /// What the compiler decides about it, worked out the first time something asks for it.
    notes: OnceLock<Notes>,
}

impl Checked {
    /// A project of which nothing is known yet.
    fn new(manifest: &Path, open: &Open) -> Self {
        Self {
            manifest: manifest.to_owned(),
            open: open.clone(),
            sources: Vec::new(),
            paths: Vec::new(),
            report: Report::default(),
            analysis: None,
            entries: Vec::new(),
            note: None,
            is_whole: true,
            names: OnceLock::new(),
            notes: OnceLock::new(),
        }
    }

    /// A project that is not checked, with only the text of an open document: what a request that changes the text
    /// before it checks it starts from.
    fn unread(manifest: &Path, open: &Open, path: &str) -> Option<Self> {
        let source = Source::project(path.to_owned(), open.get(path)?.text.clone());
        let known = Self::new(manifest, open);
        Some(Self { sources: vec![source], paths: vec![path.to_owned()], is_whole: false, ..known })
    }

    /// Checks the project of a manifest with some documents changed.
    fn of(manifest: &Path, open: &Open, scope: Scope<'_>) -> Self {
        let empty = Self { is_whole: scope == Scope::Whole, ..Self::new(manifest, open) };
        match deep(|| analysed(manifest, open, scope)) {
            Ok((project, analysis, entries)) => {
                let folders = Folders::of(&project);
                let modules = &analysis.graph.modules;
                let root = |at: usize| modules.get(at).map_or(&Root::Project, |module| &module.root);
                let paths = analysis.sources.iter().enumerate();
                let paths = paths.map(|(at, source)| folders.path(root(at), &source.path)).collect();
                let report = Report::new(analysis.found.clone());
                Self { sources: analysis.sources.clone(), paths, report, analysis: Some(analysis), entries, ..empty }
            }
            Err(ProjectError::Wrong(report, sources)) => {
                let paths = sources.iter().map(|source| shown(&empty.folder().join(&source.path))).collect();
                Self { sources, paths, report, ..empty }
            }
            Err(ProjectError::Missing(why)) => Self { note: Some(why), ..empty },
        }
    }

    /// The folder of the project.
    #[must_use]
    pub fn folder(&self) -> &Path {
        self.manifest.parent().unwrap_or(&self.manifest)
    }

    /// The routes of the project with its open documents; none when a manifest is wrong.
    #[must_use]
    pub fn routes(&self) -> Vec<Route> {
        let files = changed(&self.open);
        let project = read(&self.manifest, &self.open).ok();
        let entries = project.and_then(|project| Some(project.entries(&files, &project.context().ok()?)));
        entries.map(|entries| entries.routes).unwrap_or_default()
    }

    /// The names of its modules; none when a manifest is wrong.
    #[must_use]
    pub fn names(&self) -> Option<&Index> {
        let analysis = self.analysis.as_ref()?;
        Some(self.names.get_or_init(|| Index::of(analysis, &Units::of(analysis))))
    }

    /// What the compiler decides about its variables, which depends on all that uses them; none when the project has
    /// errors or not all of it is here.
    #[must_use]
    pub fn notes(&self) -> Option<&Notes> {
        let is_sound = self.report.diagnostics.iter().all(|d| d.severity != Severity::Error);
        let analysis = self.analysis.as_ref().filter(|_| is_sound && self.is_whole)?;
        Some(self.notes.get_or_init(|| deep(|| Notes::of(analysis))))
    }

    /// The same project after some edits, checked whole. None when an edit is out of its files.
    #[must_use]
    pub fn with(&self, edits: &[Edit]) -> Option<Self> {
        Some(Self::of(&self.manifest, &self.edited(edits)?, Scope::Whole))
    }

    /// The file of an edit after it, checked with what it imports and nothing else.
    #[must_use]
    pub fn alone(&self, edit: &Edit) -> Option<Self> {
        let open = self.edited(std::slice::from_ref(edit))?;
        Some(Self::of(&self.manifest, &open, Scope::File(self.paths.get(edit.span.file)?)))
    }

    /// The open documents after some edits, those of the edits among them.
    fn edited(&self, edits: &[Edit]) -> Option<Open> {
        let mut open = self.open.clone();
        let mut edits: Vec<&Edit> = edits.iter().collect();
        // From the last to the first, so that no edit moves the next.
        edits.sort_by_key(|edit| std::cmp::Reverse((edit.span.file, edit.span.start)));
        for edit in edits {
            let path = self.paths.get(edit.span.file)?;
            let text = &self.sources[edit.span.file].text;
            let document = open.entry(path.clone()).or_insert_with(|| Document { version: 0, text: text.clone() });
            let (before, after) =
                (document.text.get(..edit.span.start as usize)?, document.text.get(edit.span.end as usize..)?);
            document.text = [before, &edit.text, after].concat();
        }
        Some(open)
    }

    /// The bytes of a file: those of the editor when it is open.
    #[must_use]
    pub fn read(&self, path: &str) -> Option<Vec<u8>> {
        let open = self.open.get(path).map(|document| document.text.clone().into_bytes());
        open.or_else(|| std::fs::read(path).ok())
    }

    /// The source of a path.
    #[must_use]
    pub fn source(&self, path: &str) -> Option<usize> {
        self.paths.iter().position(|known| known == path)
    }

    /// The diagnostics that point into a source.
    pub fn found(&self, source: usize) -> impl Iterator<Item = &Diagnostic> {
        self.report.diagnostics.iter().filter(move |d| d.primary.as_ref().is_some_and(|p| p.span.file == source))
    }
}

/// The folders of the roots of the modules of a project.
struct Folders {
    project: PathBuf,
    std: PathBuf,
    dependencies: BTreeMap<String, String>,
}

impl Folders {
    fn of(project: &Project) -> Self {
        let context = project.context().unwrap_or_default();
        let dependencies = context.dependencies.into_iter().map(|(name, found)| (name, found.folder)).collect();
        Self { project: project.folder.clone(), std: Path::new(&context.toolchain).join("std"), dependencies }
    }

    fn path(&self, root: &Root, path: &str) -> String {
        shown(&match root {
            Root::Project => self.project.join(path),
            Root::Std => self.std.join(path),
            Root::Dependency(name) => Path::new(self.dependencies.get(name).map_or("", String::as_str)).join(path),
        })
    }
}

fn shown(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The project of a manifest, with the text that the editor has of it.
fn read(manifest: &Path, open: &Open) -> Result<Project, ProjectError> {
    match open.get(&shown(manifest)) {
        Some(document) => Project::of(manifest, &document.text),
        None => Project::find(manifest.parent().unwrap_or(manifest), Some(MANIFEST_FILE)),
    }
}

/// The files of the disk with the text of the open documents.
fn changed(open: &Open) -> Changed {
    Changed(open.iter().map(|(path, document)| (path.clone(), document.text.clone().into_bytes())).collect())
}

/// Checks a project and runs the rules, with its open documents as entry points too when it is checked whole.
fn analysed(manifest: &Path, open: &Open, scope: Scope<'_>) -> Result<(Project, Analysis, Vec<Entry>), ProjectError> {
    let project = read(manifest, open)?;
    let files = changed(open);
    if let Scope::File(path) = scope {
        let analysis = alone(&project, Path::new(path), Threads::of(None), &files)?;
        return Ok((project, analysis, Vec::new()));
    }
    let is_source = |path: &&PathBuf| is_typescript(path) && !shown(path).ends_with(".d.ts");
    let is_own = |path: &&String| self::manifest(path).as_deref() == Some(manifest);
    let paths = open.keys().filter(is_own).map(PathBuf::from);
    let paths: Vec<PathBuf> = paths.filter(|path| is_source(&path)).collect();
    let linted = linted(&project, &paths, Threads::of(None), &files)?;
    let entries = project.entries(&files, &project.context()?).entries;
    Ok((project, linted.analysis, entries))
}

/// The path of a file after links; the same path when the disk has not the file yet.
fn real(path: &str) -> String {
    let after = |path: &Path| path.canonicalize().ok();
    let given = Path::new(path);
    let in_folder = || Some(after(given.parent()?)?.join(given.file_name()?));
    after(given).or_else(in_folder).map_or_else(|| path.to_owned(), |path| shown(&path))
}

/// The paths that the editor gives to its documents.
fn linked(documents: &Overlay) -> Links {
    let mut links = Links::default();
    for (given, _) in documents.iter() {
        let real = real(given);
        let folder = manifest(&real).and_then(|manifest| manifest.parent().map(Path::to_owned));
        links.add(&real, given, &folder.unwrap_or_default());
    }
    links
}

/// The projects of an editor, each one checked again when a document of it has changed.
#[derive(Debug, Default)]
pub struct Projects {
    checked: BTreeMap<PathBuf, Checked>,
    /// The last file that was checked without the rest of its project, by its path after links.
    alone: Option<(String, Checked)>,
    /// The documents out of any project that the log has.
    outside: BTreeSet<String>,
    /// The paths the editor knows.
    links: Links,
    /// The folders the editor has open.
    folders: Vec<PathBuf>,
}

/// What a request has to know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Needs {
    /// The text of the document, which it changes and checks by itself.
    Text,
    /// The document and what it imports.
    File,
    /// The whole project.
    Project,
}

impl Needs {
    /// What a method needs. One about the uses of a name, or about what the compiler decides from them, needs the whole
    /// project.
    fn of(method: &str) -> Self {
        match method {
            "textDocument/completion" => Self::Text,
            "textDocument/definition"
            | "textDocument/typeDefinition"
            | "textDocument/documentSymbol"
            | "textDocument/foldingRange"
            | "textDocument/selectionRange"
            | "textDocument/signatureHelp"
            | "textDocument/semanticTokens/full"
            | "textDocument/hover" => Self::File,
            _ => Self::Project,
        }
    }
}

/// A document a request asks about, in its project.
#[derive(Clone, Copy, Debug)]
pub struct Asked<'a> {
    /// The project.
    pub project: &'a Checked,
    /// The document, as a source of the project.
    pub source: usize,
}

impl Projects {
    /// The projects with open documents, by their manifests, with the documents, and the documents of no project.
    fn opened(documents: &Overlay) -> (BTreeSet<PathBuf>, Open, Vec<String>) {
        let (mut projects, mut open, mut outside) = (BTreeSet::new(), Open::new(), Vec::new());
        for (path, document) in documents.iter() {
            let real = real(path);
            if let Some(manifest) = manifest(&real) {
                projects.insert(manifest);
                open.insert(real, document.clone());
            } else {
                outside.push(path.to_owned());
            }
        }
        (projects, open, outside)
    }

    /// The project of an open document, by its path after links, with what it is checked with.
    fn holder(path: &str, documents: &Overlay) -> Option<(PathBuf, Open)> {
        let (_, open, _) = Self::opened(documents);
        Some((manifest(path)?, open)).filter(|(_, open)| open.contains_key(path))
    }

    /// The document of the parameters of a request in its project, checked with the text it has now as far as the
    /// request needs; none for a document out of any project, or that its project does not read.
    fn asked(&mut self, params: &Value, documents: &Overlay, needs: Needs) -> Option<Asked<'_>> {
        let path = real(&document(params)?);
        let (manifest, open) = Self::holder(&path, documents)?;
        let is_current = self.checked.get(&manifest).is_some_and(|checked| checked.open == open);
        let project = match needs {
            Needs::Text => &self.alone.insert((path.clone(), Checked::unread(&manifest, &open, &path)?)).1,
            Needs::File if !is_current => self.file(&manifest, &open, &path),
            Needs::File | Needs::Project => {
                self.renew(&manifest, &open);
                self.checked.get(&manifest)?
            }
        };
        Some(Asked { project, source: project.source(&path)? })
    }

    /// A file checked with what it imports, again when a document has changed.
    fn file(&mut self, manifest: &Path, open: &Open, path: &str) -> &Checked {
        let known = self.alone.take().filter(|(of, checked)| {
            of == path && checked.open == *open && checked.manifest == manifest && checked.analysis.is_some()
        });
        let check = || (path.to_owned(), Checked::of(manifest, open, Scope::File(path)));
        &self.alone.insert(known.unwrap_or_else(check)).1
    }

    /// The answer to `workspace/symbol`, over the projects of the open documents.
    fn symbols(&mut self, params: &Value, documents: &Overlay) -> Result<Value, Refusal> {
        self.links = linked(documents);
        let query = params.get("query").and_then(Value::as_str).ok_or_else(Refusal::parameters)?;
        let (projects, open, _) = Self::opened(documents);
        for manifest in projects {
            self.renew(&manifest, &open);
        }
        let uri = |path: &str| self.uri(path);
        let found = self.checked.values().flat_map(|project| handlers::symbols::of_project(project, query, &uri));
        Ok(Value::Array(found.collect()))
    }

    /// Checks a project again when its open documents are not those of the last time.
    fn renew(&mut self, manifest: &Path, open: &Open) {
        if self.checked.get(manifest).is_none_or(|checked| checked.open != *open) {
            self.checked.insert(manifest.to_owned(), Checked::of(manifest, open, Scope::Whole));
        }
    }

    /// The URI of a file, by the path the editor knows.
    fn uri(&self, path: &str) -> String {
        self.links.uri(path)
    }
}

/// The answer to `textDocument/formatting`, which needs no check of the project.
fn formatted(params: &Value, documents: &Overlay) -> Result<Value, Refusal> {
    let path = document(params).ok_or_else(Refusal::parameters)?;
    match documents.get(&path) {
        Some(document) if manifest(&real(&path)).is_some() => handlers::formatting::answer(&path, &document.text),
        _ => Ok(Value::Null),
    }
}

/// The answer to `textDocument/completion` in a manifest, which is no module of its project; none for another document.
fn completed(params: &Value, documents: &Overlay) -> Option<Result<Value, Refusal>> {
    let path = document(params)?;
    let is_manifest = Path::new(&path).file_name().is_some_and(|name| name == MANIFEST_FILE);
    is_manifest.then(|| documents.get(&path).map_or(Ok(Value::Null), |d| handlers::manifest::answer(&d.text, params)))
}

/// The path of the document of some parameters, as the editor gives it.
fn document(params: &Value) -> Option<String> {
    uri::path(params.get("textDocument")?.get("uri")?.as_str()?)
}

/// What is found in each file, once: a package is checked as a project, and again in those that import it.
fn together(files: impl Iterator<Item = Published>) -> Vec<Published> {
    let mut all: Vec<Published> = Vec::new();
    for (uri, found) in files {
        if let Some((_, known)) = all.iter_mut().find(|(other, _)| *other == uri) {
            let new: Vec<Value> = found.into_iter().filter(|one| !known.contains(one)).collect();
            known.extend(new);
        } else {
            all.push((uri, found));
        }
    }
    all
}

/// The manifest of the project of a file.
fn manifest(real: &str) -> Option<PathBuf> {
    Project::path(Path::new(real).parent()?, None).ok()
}

impl Language for Projects {
    fn capabilities(&self) -> Value {
        let kinds = Value::Array(handlers::actions::KINDS.map(Value::from).to_vec());
        let saves = object([("includeText", false.into())]);
        // Each change is sent as its range.
        let changes = object([("openClose", true.into()), ("change", 2_i64.into()), ("save", saves)]);
        let names = |names: &[&str]| Value::Array(names.iter().map(|name| (*name).into()).collect());
        let legend =
            [("tokenTypes", names(&handlers::tokens::TYPES)), ("tokenModifiers", names(&handlers::tokens::MODIFIERS))];
        let tokens = object([("legend", object(legend)), ("full", true.into())]);
        object([
            ("positionEncoding", "utf-16".into()),
            ("textDocumentSync", changes),
            ("codeActionProvider", object([("codeActionKinds", kinds)])),
            ("documentFormattingProvider", true.into()),
            ("definitionProvider", true.into()),
            ("typeDefinitionProvider", true.into()),
            ("referencesProvider", true.into()),
            ("implementationProvider", true.into()),
            ("hoverProvider", true.into()),
            ("codeLensProvider", object([])),
            ("completionProvider", object([("triggerCharacters", Value::Array(vec![".".into(), "/".into()]))])),
            ("semanticTokensProvider", tokens),
            ("inlayHintProvider", true.into()),
            ("signatureHelpProvider", object([("triggerCharacters", Value::Array(vec!["(".into(), ",".into()]))])),
            ("documentSymbolProvider", true.into()),
            ("workspaceSymbolProvider", true.into()),
            ("foldingRangeProvider", true.into()),
            ("selectionRangeProvider", true.into()),
            ("renameProvider", object([("prepareProvider", true.into())])),
        ])
    }

    fn open(&mut self, folders: Vec<PathBuf>) {
        self.folders = folders;
    }

    fn watched(&self) -> Vec<&'static str> {
        WATCHED.to_vec()
    }

    fn reads(&self, path: &str) -> bool {
        // The names of the folders above those of the editor say nothing: a project may be in one that is called `dist`.
        let inside = self.folders.iter().filter_map(|folder| Path::new(path).strip_prefix(folder).ok()?.to_str());
        let inside = inside.min_by_key(|own| own.len());
        let mut folders: Vec<&str> = inside.unwrap_or(path).split('/').collect();
        let name = folders.pop().unwrap_or_default();
        let is_declared = path.contains(DECLARED);
        let is_written = |folder: &&str| folder.starts_with('.') || WRITTEN.contains(folder);
        !name.starts_with('.') && (is_declared || !folders.iter().any(is_written))
    }

    fn check(&mut self, documents: &Overlay) -> Found {
        let (projects, open, outside) = Self::opened(documents);
        self.links = linked(documents);
        // What it imports may be another file now.
        self.alone = None;
        self.checked = projects
            .into_iter()
            .map(|manifest| (manifest.clone(), Checked::of(&manifest, &open, Scope::Whole)))
            .collect();
        let uri = |path: &str| self.uri(path);
        let files = self
            .checked
            .iter()
            .flat_map(|(manifest, project)| handlers::diagnostics::of(project, &shown(manifest), &uri));
        let files = together(files);
        let mut notes: Vec<String> = self.checked.values().filter_map(|project| project.note.clone()).collect();
        let new = outside.iter().filter(|path| !self.outside.contains(*path));
        notes.extend(
            new.map(|path| {
                format!("`{path}` is in no project: there is no `{MANIFEST_FILE}` in its folder or above it")
            }),
        );
        self.outside = outside.into_iter().collect();
        Found { files, notes }
    }

    fn glance(&mut self, path: &str, documents: &Overlay) -> Option<Published> {
        let path = real(path);
        let (manifest, open) = Self::holder(&path, documents)?;
        let links = linked(documents);
        let uri = |path: &str| links.uri(path);
        let project = self.file(&manifest, &open, &path);
        project.analysis.as_ref()?;
        let own = uri(&path);
        let mut files = handlers::diagnostics::of(project, &shown(&manifest), &uri);
        let found = files.iter().position(|(file, _)| *file == own).map(|at| files.swap_remove(at).1);
        Some((own, found.unwrap_or_default()))
    }

    fn answer(&mut self, method: &str, params: &Value, documents: &Overlay) -> Option<Result<Value, Refusal>> {
        if method == "textDocument/completion"
            && let Some(answer) = completed(params, documents)
        {
            return Some(answer);
        }
        let handler: handlers::Handler = match method {
            "textDocument/formatting" => return Some(formatted(params, documents)),
            "textDocument/codeAction" => handlers::actions::answer,
            "textDocument/codeLens" => handlers::lenses::answer,
            "textDocument/completion" => handlers::completion::answer,
            "textDocument/definition" => handlers::navigation::definition,
            "textDocument/typeDefinition" => handlers::navigation::type_definition,
            "textDocument/references" => handlers::navigation::references,
            "textDocument/implementation" => handlers::navigation::implementation,
            "textDocument/documentSymbol" => handlers::symbols::of_document,
            "textDocument/foldingRange" => handlers::ranges::folding,
            "textDocument/selectionRange" => handlers::ranges::selection,
            "workspace/symbol" => return Some(self.symbols(params, documents)),
            "textDocument/inlayHint" => handlers::hints::answer,
            "textDocument/signatureHelp" => handlers::signature::answer,
            "textDocument/semanticTokens/full" => handlers::tokens::answer,
            "textDocument/hover" => handlers::hover::answer,
            "textDocument/prepareRename" => handlers::rename::prepare,
            "textDocument/rename" => handlers::rename::answer,
            _ => return None,
        };
        // The answer to a request about a document the server does not know is that there is nothing.
        let links = linked(documents);
        let Some(asked) = self.asked(params, documents, Needs::of(method)) else { return Some(Ok(Value::Null)) };
        let uri = |path: &str| links.uri(path);
        Some(handler(asked, params, &uri))
    }
}
