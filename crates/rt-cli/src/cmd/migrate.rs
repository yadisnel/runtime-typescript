//! `rt migrate`: the project of another framework as a new project of rt.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rt_fmt::{FileKind, format};
use rt_migrate::{File, Migrated, express, next, remix};
use rt_names::MANIFEST_FILE;
use rt_project::analysis::{readable, source_files};
use rt_project::pool::deep;
use rt_project::templates::DEFAULT;

use crate::args::{Invocation, UsageError};
use crate::cmd::new::{name_of, write};
use crate::commands::{Output, exit};

/// What converts the files of a project.
type Convert = fn(&[File]) -> Migrated;

/// The frameworks that it reads.
const FRAMEWORKS: [(&str, Convert); 3] =
    [("express", express::migrate), ("next", next::migrate), ("remix", remix::migrate)];
/// The folders of what a build gives, which no project is written in.
const BUILT: [&str; 3] = ["dist/", "build/", "coverage/"];
const REPORT: &str = "migrate-report.md";
/// The files that a server gives as they are.
const PUBLIC: &str = "public";

/// Converts a project into a new folder.
pub fn run(invocation: &Invocation) -> Output {
    match asked(invocation) {
        Ok(asked) => asked.migrate(invocation),
        Err(message) => Output::usage(&UsageError { message, command: Some(invocation.command.name) }),
    }
}

struct Asked {
    from: PathBuf,
    convert: Convert,
    /// The new folder, as the command names it, and from the one of the process.
    given: String,
    to: PathBuf,
    report: PathBuf,
}

/// The folder of the new project beside the old one, as the command names it.
fn beside(given: &str, from: &Path) -> Result<String, String> {
    let own: PathBuf = Path::new(given).components().collect();
    if own.file_name().is_some() {
        return Ok(format!("{}-rt", own.display()));
    }
    // `.` and `..` do not say the name of the folder.
    let real = from.canonicalize().map_err(|error| format!("cannot read `{given}`: {error}"))?;
    let name = real.file_name().ok_or("`--out` says the folder of the new project")?;
    let above = if own == Path::new(".") { PathBuf::from("..") } else { own.join("..") };
    Ok(format!("{}-rt", above.join(name).display()))
}

fn asked(invocation: &Invocation) -> Result<Asked, String> {
    let given = invocation.arguments.first().ok_or("`rt migrate` needs the folder of a project")?;
    let from = invocation.folder().join(given);
    if !from.is_dir() {
        return Err(format!("`{given}` is not a folder"));
    }
    let known = FRAMEWORKS.map(|(name, _)| name).join(", ");
    let framework = invocation.value("--from").ok_or_else(|| format!("`--from` says the framework: {known}"))?;
    let found = FRAMEWORKS.iter().find(|(name, _)| *name == framework);
    let (_, convert) = *found.ok_or_else(|| format!("`--from` is one of {known}, not `{framework}`"))?;
    let out = invocation.value("--out").map_or_else(|| beside(given, &from), |out| Ok(out.to_owned()))?;
    let to = invocation.folder().join(&out);
    if to.exists() && fs::read_dir(&to).is_ok_and(|mut entries| entries.next().is_some()) {
        return Err(format!("the folder `{out}` is not empty"));
    }
    let report = invocation.value("--report").map_or_else(|| to.join(REPORT), |path| invocation.folder().join(path));
    Ok(Asked { from, convert, given: out, to, report })
}

impl Asked {
    fn migrate(&self, invocation: &Invocation) -> Output {
        let files = match sources(&self.from) {
            Ok(files) => files,
            Err((path, error)) => return cannot("read", &path, &error),
        };
        let migrated = deep(|| migrated(self.convert, &files));
        let (done, left) = migrated.report.counts();
        if let Err((path, error)) = self.written(&migrated) {
            return cannot("write", &path, &error);
        }
        if invocation.has("--quiet") {
            return Output::default();
        }
        Output::note(format!(
            "converted {done} parts into `{}` and left {left}, which `{}` lists\n\nTo check it:\n\n  cd {}\n  rt check\n",
            self.given,
            self.report.file_name().unwrap_or_default().to_string_lossy(),
            self.given
        ))
    }

    /// Copies a file that the program imports, when the old project has it.
    fn copy(&self, from: &str, to: &str) -> Result<(), (PathBuf, io::Error)> {
        let (from, to) = (self.from.join(from), self.to.join(to));
        if !from.is_file() {
            return Ok(());
        }
        let folder = to.parent().map_or(Ok(()), fs::create_dir_all);
        folder.and_then(|()| fs::copy(&from, &to)).map(drop).map_err(|error| (from, error))
    }

    /// Writes the new project: the files of a template, the converted ones, those of `public/` and the report.
    fn written(&self, migrated: &Migrated) -> Result<(), (PathBuf, io::Error)> {
        // There is an example in the template only for a project without code.
        let mut files = DEFAULT.files(&name_of(&self.to), |_| true);
        for (_, text) in files.iter_mut().filter(|(path, _)| *path == MANIFEST_FILE) {
            text.extend(migrated.port.map(|port| format!("\n[server]\nport = {port}\n")));
            text.extend(migrated.database.as_ref().map(|url| format!("\n[database]\nurl = {url:?}\n")));
        }
        files.extend(migrated.files.iter().map(|file| (file.path.as_str(), file.text.clone())));
        write(&self.to, &files)?;
        copied(&self.from.join(PUBLIC), &self.to.join(PUBLIC))?;
        for (from, to) in &migrated.copies {
            self.copy(from, to)?;
        }
        fs::write(&self.report, migrated.report.markdown()).map_err(|error| (self.report.clone(), error))
    }
}

/// The TypeScript files of a project that somebody wrote for its program.
fn sources(folder: &Path) -> Result<Vec<File>, (PathBuf, io::Error)> {
    let mut paths = Vec::new();
    source_files(folder, Path::new(""), &mut paths);
    schemas(folder, &mut paths);
    let is_own = |path: &&String| !BUILT.iter().any(|built| path.starts_with(built)) && !path.ends_with(".config.ts");
    let read = |path: &String| {
        let bytes = fs::read(folder.join(path)).map_err(|error| (folder.join(path), error))?;
        Ok(File { path: path.clone(), text: readable(&bytes).replace("\r\n", "\n") })
    };
    paths.iter().filter(is_own).map(read).collect()
}

/// The files of the schema of Prisma, in their folder or in the one of the project.
fn schemas(folder: &Path, paths: &mut Vec<String>) {
    let mut own = Vec::new();
    for inside in ["", "prisma", "prisma/schema"] {
        let names = fs::read_dir(folder.join(inside)).into_iter().flatten().flatten();
        let names = names.filter_map(|entry| Path::new(inside).join(entry.file_name()).to_str().map(str::to_owned));
        own.extend(names.filter(|path| Path::new(path).extension().is_some_and(|end| end == "prisma")));
    }
    own.sort_unstable();
    paths.extend(own);
}

/// The project converted, in the style of `rt fmt`.
fn migrated(convert: Convert, files: &[File]) -> Migrated {
    let made = convert(files);
    let formatted = |file: File| {
        let end = Path::new(&file.path).extension().and_then(|end| end.to_str());
        let kind = match end {
            Some("ts") => FileKind::Ts,
            Some("tsx") => FileKind::Tsx,
            // The statements of a migration, or a schema that stays.
            _ => return file,
        };
        // One with a syntax error stays as it was, and the report has it.
        let text = format(&file.text, kind).unwrap_or(file.text);
        File { path: file.path, text }
    };
    Migrated { files: made.files.into_iter().map(formatted).collect(), ..made }
}

/// Copies a folder with what it has, when there is one.
fn copied(from: &Path, to: &Path) -> Result<(), (PathBuf, io::Error)> {
    if !from.is_dir() {
        return Ok(());
    }
    let of = |path: &Path| {
        let path = path.to_path_buf();
        move |error| (path, error)
    };
    fs::create_dir_all(to).map_err(of(to))?;
    for entry in fs::read_dir(from).map_err(of(from))? {
        let entry = entry.map_err(of(from))?;
        let (path, place) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            copied(&path, &place)?;
        } else {
            fs::copy(&path, &place).map_err(of(&path))?;
        }
    }
    Ok(())
}

fn cannot(action: &str, path: &Path, error: &io::Error) -> Output {
    Output::error(&format!("cannot {action} `{}`: {error}", path.display()), exit::ENVIRONMENT)
}
