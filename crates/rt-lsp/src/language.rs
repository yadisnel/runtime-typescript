//! The projects of the open documents, each checked with the text the editor has (FR-002).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use rt_json_core::Value;
use rt_names::MANIFEST_FILE;
use rt_project::analysis::{Analysis, is_typescript};
use rt_project::disk::Changed;
use rt_project::linted::linted;
use rt_project::pool::{Threads, deep};
use rt_project::project::{Project, ProjectError};
use rtc_diag::{Diagnostic, Edit, Report, Severity, Source};
use rtc_resolve::entries::Entry;
use rtc_resolve::rules::Root;

use crate::handlers;
use crate::links::Links;
use crate::message::object;
use crate::names::{Index, Units};
use crate::notes::Notes;
use crate::overlay::{Document, Overlay};
use crate::server::{Found, Language, Refusal};
use crate::uri;

/// The open documents of a project, by their path after links.
type Open = BTreeMap<String, Document>;

/// A project as it was the last time it was checked.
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
            names: OnceLock::new(),
            notes: OnceLock::new(),
        }
    }

    /// Checks the project of a manifest with some documents changed.
    fn of(manifest: &Path, open: &Open) -> Self {
        let empty = Self::new(manifest, open);
        match deep(|| analysed(manifest, open)) {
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

    /// The names of its modules; none when a manifest is wrong.
    #[must_use]
    pub fn names(&self) -> Option<&Index> {
        let analysis = self.analysis.as_ref()?;
        Some(self.names.get_or_init(|| Index::of(analysis, &Units::of(analysis))))
    }

    /// What the compiler decides about its variables; none when the project has errors.
    #[must_use]
    pub fn notes(&self) -> Option<&Notes> {
        let is_sound = self.report.diagnostics.iter().all(|d| d.severity != Severity::Error);
        let analysis = self.analysis.as_ref().filter(|_| is_sound)?;
        Some(self.notes.get_or_init(|| deep(|| Notes::of(analysis))))
    }

    /// The same project after some edits, checked. None when an edit is out of its files.
    #[must_use]
    pub fn with(&self, edits: &[Edit]) -> Option<Self> {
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
        Some(Self::of(&self.manifest, &open))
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

/// Checks a project and runs the rules, with its open documents as entry points too.
fn analysed(manifest: &Path, open: &Open) -> Result<(Project, Analysis, Vec<Entry>), ProjectError> {
    let given = open.get(&shown(manifest)).map(|document| document.text.as_str());
    let project = match given {
        Some(text) => Project::of(manifest, text)?,
        None => Project::find(manifest.parent().unwrap_or(manifest), Some(MANIFEST_FILE))?,
    };
    let files =
        Changed(open.iter().map(|(path, document)| (path.clone(), document.text.clone().into_bytes())).collect());
    let is_source = |path: &&PathBuf| is_typescript(path) && !shown(path).ends_with(".d.ts") && path.is_file();
    let paths: Vec<PathBuf> = open.keys().map(PathBuf::from).filter(|path| is_source(&path)).collect();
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

/// The projects of an editor, each one checked again when a document of it has changed.
#[derive(Debug, Default)]
pub struct Projects {
    checked: BTreeMap<PathBuf, Checked>,
    /// The documents out of any project that the log has.
    outside: BTreeSet<String>,
    /// The paths the editor knows.
    links: Links,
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
    /// The open documents of each project, by its manifest, and those of none.
    fn opened(documents: &Overlay) -> (BTreeMap<PathBuf, Open>, Vec<String>) {
        let mut projects: BTreeMap<PathBuf, Open> = BTreeMap::new();
        let mut outside = Vec::new();
        for (path, document) in documents.iter() {
            let real = real(path);
            match manifest(&real) {
                Some(manifest) => drop(projects.entry(manifest).or_default().insert(real, document.clone())),
                None => outside.push(path.to_owned()),
            }
        }
        (projects, outside)
    }

    /// The document of the parameters of a request in its project, checked with the text it has now; none for a
    /// document out of any project, or that its project does not read.
    fn asked(&mut self, params: &Value, documents: &Overlay) -> Option<Asked<'_>> {
        let path = real(&document(params)?);
        let (projects, _) = Self::opened(documents);
        let (manifest, open) = projects.into_iter().find(|(_, open)| open.contains_key(&path))?;
        self.renew(&manifest, &open);
        let project = self.checked.get(&manifest)?;
        Some(Asked { project, source: project.source(&path)? })
    }

    /// The answer to `workspace/symbol`, over the projects of the open documents.
    fn symbols(&mut self, params: &Value, documents: &Overlay) -> Result<Value, Refusal> {
        let query = params.get("query").and_then(Value::as_str).ok_or_else(Refusal::parameters)?;
        for (manifest, open) in Self::opened(documents).0 {
            self.renew(&manifest, &open);
        }
        let uri = |path: &str| self.uri(path);
        let found = self.checked.values().flat_map(|project| handlers::symbols::of_project(project, query, &uri));
        Ok(Value::Array(found.collect()))
    }

    /// Checks a project again when its open documents are not those of the last time.
    fn renew(&mut self, manifest: &Path, open: &Open) {
        if self.checked.get(manifest).is_none_or(|checked| checked.open != *open) {
            self.checked.insert(manifest.to_owned(), Checked::of(manifest, open));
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
            ("completionProvider", object([("triggerCharacters", Value::Array(vec![".".into()]))])),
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

    fn open(&mut self, _: Vec<PathBuf>) {}

    fn check(&mut self, documents: &Overlay) -> Found {
        let (projects, outside) = Self::opened(documents);
        self.links = Links::default();
        for (given, _) in documents.iter() {
            let real = real(given);
            let folder = manifest(&real).and_then(|manifest| manifest.parent().map(Path::to_owned));
            self.links.add(&real, given, &folder.unwrap_or_default());
        }
        self.checked =
            projects.iter().map(|(manifest, open)| (manifest.clone(), Checked::of(manifest, open))).collect();
        let uri = |path: &str| self.uri(path);
        let files = self
            .checked
            .iter()
            .flat_map(|(manifest, project)| handlers::diagnostics::of(project, &shown(manifest), &uri));
        let files = files.collect();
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
        let links = self.links.clone();
        let Some(asked) = self.asked(params, documents) else { return Some(Ok(Value::Null)) };
        let uri = |path: &str| links.uri(path);
        Some(handler(asked, params, &uri))
    }
}
