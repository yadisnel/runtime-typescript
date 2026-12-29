//! `rt fmt`: the source files in the one style of rt (063 FR-002).

use std::collections::BTreeSet;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::{fs, io};

use rt_fmt::{Failure, FileKind, format};
use rt_project::analysis::{is_typescript, place, readable, source_files};
use rt_project::pool::deep;
use rtc_diag::{Diagnostic, Report, Source};
use rtc_syntax::parse::parse_file;

use crate::args::{Invocation, UsageError};
use crate::cmd::check::{in_folder, printed, without_project};
use crate::cmd::members::{Member, chosen};
use crate::cmd::project;
use crate::commands::{Output, exit};

/// The name of the standard input when the command gives none.
const UNNAMED: &str = "stdin.ts";

/// Formats files, or says which ones are not formatted.
pub fn run(invocation: &Invocation) -> Output {
    if invocation.has("--stdin") {
        return piped(invocation);
    }
    let targets = if invocation.arguments.is_empty() {
        match project(invocation).and_then(|project| chosen(invocation, project)) {
            Ok(members) => members.iter().flat_map(of_member).collect(),
            Err(error) => return without_project(invocation, error),
        }
    } else {
        match of_paths(invocation) {
            Ok(targets) => targets,
            Err(message) => return Output::error(&message, exit::CONFIGURATION),
        }
    };
    let mut done = Done::default();
    for target in &targets {
        match fs::read(&target.path) {
            Ok(bytes) => done.add(target, &bytes),
            Err(error) => return unusable("read", target, &error),
        }
    }
    if !invocation.has("--check") {
        for (target, text) in &done.changed {
            if let Err(error) = fs::write(&target.path, text) {
                return unusable("write", target, &error);
            }
        }
    }
    done.printed(invocation, targets.len())
}

fn unusable(what: &str, target: &Target, error: &io::Error) -> Output {
    Output::error(&format!("cannot {what} `{}`: {error}", target.shown), exit::ENVIRONMENT)
}

/// A file to format, and its name for the person.
#[derive(Debug)]
struct Target {
    path: PathBuf,
    shown: String,
}

/// The files of a project; those of a member of a workspace are named from its root.
fn of_member(member: &Member) -> Vec<Target> {
    let folder = &member.project.folder;
    let inside = member.path.as_deref().filter(|path| *path != ".").unwrap_or_default();
    let mut files = Vec::new();
    source_files(folder, Path::new(""), &mut files);
    let target =
        |file: String| Target { path: folder.join(&file), shown: Path::new(inside).join(file).display().to_string() };
    files.into_iter().map(target).collect()
}

/// The files of the paths of the command line, each once.
fn of_paths(invocation: &Invocation) -> Result<Vec<Target>, String> {
    let mut seen = BTreeSet::new();
    let mut targets = Vec::new();
    for argument in &invocation.arguments {
        let path = in_folder(invocation, argument);
        let missing = |why: &str| format!("cannot format `{argument}`: {why}");
        let real = path.canonicalize().map_err(|error| missing(&error.to_string()))?;
        let mut files = Vec::new();
        if real.is_file() && is_typescript(&real) {
            files.push(Target { path: real, shown: argument.clone() });
        } else {
            let mut inside = Vec::new();
            source_files(&real, Path::new(""), &mut inside);
            let shown = |file: &String| Path::new(argument).join(file).display().to_string();
            files.extend(inside.iter().map(|file| Target { path: real.join(file), shown: shown(file) }));
        }
        if files.is_empty() {
            return Err(missing("it has no TypeScript file"));
        }
        targets.extend(files.into_iter().filter(|target| seen.insert(target.path.clone())));
    }
    Ok(targets)
}

/// What came of the files.
#[derive(Debug, Default)]
struct Done<'t> {
    /// Those whose text changes, with the new one.
    changed: Vec<(&'t Target, String)>,
    /// The syntax errors, and the files they point into.
    found: Vec<Diagnostic>,
    sources: Vec<Source>,
    /// The files the formatter would have broken.
    broken: Vec<&'t Target>,
}

impl<'t> Done<'t> {
    fn add(&mut self, target: &'t Target, bytes: &[u8]) {
        match formatted(&target.shown, bytes) {
            Ok(text) if text.as_bytes() == bytes => {}
            Ok(text) => self.changed.push((target, text)),
            Err(Failure::Changed) => self.broken.push(target),
            Err(Failure::Syntax(errors)) => {
                let file = self.sources.len();
                self.sources.push(Source::project(&target.shown, readable(bytes)));
                self.found.extend(errors.iter().map(|d| place(d.code, &d.message, (file, d.start, d.end), "")));
            }
        }
    }

    /// What the command prints after `total` files.
    fn printed(self, invocation: &Invocation, total: usize) -> Output {
        let (check, changed) = (invocation.has("--check"), self.changed.len());
        let failed = !self.found.is_empty() || !self.broken.is_empty();
        let mut output = self.errors(invocation);
        if check {
            output.out = self.changed.iter().flat_map(|(target, _)| [target.shown.as_str(), "\n"]).collect();
        }
        if failed || (check && changed > 0) {
            output.code = exit::FAILURE;
        }
        let files = if total == 1 { "1 file".to_owned() } else { format!("{total} files") };
        let verb = |count: usize| if count == 1 { "is" } else { "are" };
        let summary = match changed {
            0 if failed => String::new(),
            0 => format!("{files} {} formatted\n", verb(total)),
            _ if check => format!("{changed} of {files} {} not formatted; `rt fmt` formats them\n", verb(changed)),
            _ => format!("formatted {changed} of {files}\n"),
        };
        if !invocation.has("--quiet") {
            output.err.push_str(&summary);
        }
        output
    }

    /// The files that stay as they are, each with its reason.
    fn errors(&self, invocation: &Invocation) -> Output {
        let mut output = Output::default();
        if !self.found.is_empty() {
            output = printed(invocation, &Report::new(self.found.clone()), &self.sources);
        }
        for target in &self.broken {
            let shown = &target.shown;
            let line = format!("error: `{shown}` stays as it is: a defect of `rt fmt` gives another program\n");
            output.err.push_str(&line);
        }
        output
    }
}

/// The new text of a file.
fn formatted(name: &str, bytes: &[u8]) -> Result<String, Failure> {
    let kind = match Path::new(name).extension() {
        Some(extension) if extension == "tsx" => FileKind::Tsx,
        _ if name.ends_with(".d.ts") => FileKind::Dts,
        _ => FileKind::Ts,
    };
    deep(|| match std::str::from_utf8(bytes) {
        Ok(text) => format(text, kind),
        Err(_) => Err(Failure::Syntax(parse_file(bytes, kind).diagnostics)),
    })
}

/// `--stdin`: one file from the standard input to the standard output.
fn piped(invocation: &Invocation) -> Output {
    let shown = match invocation.arguments.as_slice() {
        [] => UNNAMED.to_owned(),
        [name] => name.clone(),
        _ => {
            let message = "`--stdin` reads one file: give one name at most".to_owned();
            return Output::usage(&UsageError { message, command: Some("fmt") });
        }
    };
    let mut bytes = Vec::new();
    let target = Target { path: PathBuf::new(), shown };
    if let Err(error) = io::stdin().read_to_end(&mut bytes) {
        return unusable("read", &target, &error);
    }
    let mut done = Done::default();
    done.add(&target, &bytes);
    let mut output = done.errors(invocation);
    let changed = done.changed.into_iter().next().map(|(_, text)| text);
    if !output.err.is_empty() {
        output.code = exit::FAILURE;
    } else if !invocation.has("--check") {
        // Without a change the input is UTF-8 and is its own result.
        output.out = changed.unwrap_or_else(|| String::from_utf8_lossy(&bytes).into_owned());
    } else if changed.is_some() {
        (output.out, output.code) = (format!("{}\n", target.shown), exit::FAILURE);
    }
    output
}
