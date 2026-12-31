//! `rt new` and `rt init`: the files of a new project.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use rt_names::MANIFEST_FILE;
use rt_project::schema::{NAME_RULE, is_name};
use rt_project::templates::{ALL, DEFAULT, Template};

use crate::args::{Invocation, UsageError};
use crate::commands::{Output, exit};

/// The name of a project whose folder gives none.
const UNNAMED: &str = "app";

/// Creates a project in a folder of its own.
pub fn run(invocation: &Invocation) -> Output {
    match asked(invocation) {
        Ok(new) => new.create(invocation),
        Err(message) => wrong(invocation, message),
    }
}

/// Adds to the folder of the command the files that it lacks.
pub fn init(invocation: &Invocation) -> Output {
    let folder = invocation.folder();
    let template = match template(invocation) {
        Ok(template) => template,
        Err(message) => return wrong(invocation, message),
    };
    let name = match folder.canonicalize() {
        Ok(folder) => name_of(&folder),
        Err(error) => return cannot(folder, &error),
    };
    let there = |path: &str| folder.join(path).symlink_metadata().is_ok();
    let missing: Vec<_> = template.files(&name, there).into_iter().filter(|(path, _)| !there(path)).collect();
    if let Err((path, error)) = write(folder, &missing) {
        return cannot(&path, &error);
    }
    if invocation.has("--quiet") {
        return Output::default();
    }
    if missing.is_empty() {
        return Output::note("nothing to add: every file is there\n".to_owned());
    }
    Output::note(missing.iter().map(|(path, _)| format!("added {path}\n")).collect::<Vec<_>>().concat())
}

/// A project to create.
struct New<'a> {
    /// Its folder, as the command names it.
    given: &'a str,
    /// Its folder, from the one of the process.
    folder: PathBuf,
    name: String,
    template: Template,
    registry: Option<&'a str>,
}

/// What `rt new` was asked for, or why it cannot be made.
fn asked(invocation: &Invocation) -> Result<New<'_>, String> {
    let given = invocation.arguments.first().ok_or("`rt new` needs the name of the project")?;
    let folder = invocation.folder().join(given);
    // `@scope/name` is a name, and any other path has it in its last part.
    let last = || folder.file_name().and_then(|name| name.to_str()).unwrap_or(given);
    let name = if is_name(given) { given } else { last() }.to_owned();
    if !is_name(&name) {
        return Err(format!("`{name}` cannot name a package; {NAME_RULE}"));
    }
    if folder.is_file() {
        return Err(format!("`{given}` is a file"));
    }
    if fs::read_dir(&folder).is_ok_and(|mut entries| entries.next().is_some()) {
        return Err(format!("the folder `{given}` is not empty"));
    }
    let registry = invocation.value("--registry");
    if let Some(address) = registry.filter(|address| !is_address(address)) {
        return Err(format!("`--registry` is an address that starts with https:// or http://, not `{address}`"));
    }
    Ok(New { given, folder, name, template: template(invocation)?, registry })
}

/// Whether a text is an address that `rt.toml` can hold as it is.
fn is_address(text: &str) -> bool {
    let host = text.strip_prefix("https://").or_else(|| text.strip_prefix("http://"));
    host.is_some_and(|host| !host.is_empty())
        && text.bytes().all(|b| b.is_ascii_graphic() && !matches!(b, b'"' | b'\\' | b'<' | b'>'))
}

fn template(invocation: &Invocation) -> Result<Template, String> {
    let Some(name) = invocation.value("--template") else { return Ok(DEFAULT) };
    ALL.into_iter().find(|template| template.name == name).ok_or_else(|| {
        let names: Vec<&str> = ALL.iter().map(|template| template.name).collect();
        format!("`--template` is one of {}, not `{name}`", names.join(", "))
    })
}

impl New<'_> {
    fn create(&self, invocation: &Invocation) -> Output {
        let mut files = self.template.files(&self.name, |_| false);
        for (_, text) in files.iter_mut().filter(|(path, _)| *path == MANIFEST_FILE) {
            text.extend(self.registry.map(|address| format!("\n[registries]\ndefault = \"{address}\"\n")));
        }
        if let Err((path, error)) = write(&self.folder, &files) {
            return cannot(&path, &error);
        }
        if !invocation.has("--no-git")
            && !in_repository(&self.folder)
            && let Err(why) = repository(&self.folder)
        {
            let given = self.given;
            let message = format!("created `{given}` without a git repository: {why}; `--no-git` does not ask for one");
            return Output::error(&message, exit::ENVIRONMENT);
        }
        if invocation.has("--quiet") {
            return Output::default();
        }
        let (given, template) = (self.given, self.template.name);
        Output::note(format!(
            "created `{given}` with the template `{template}`\n\nTo check it:\n\n  cd {given}\n  rt check\n"
        ))
    }
}

/// Whether a folder is inside a git repository.
fn in_repository(folder: &Path) -> bool {
    folder.canonicalize().is_ok_and(|folder| folder.ancestors().any(|folder| folder.join(".git").exists()))
}

/// Makes a git repository in a folder.
fn repository(folder: &Path) -> Result<(), String> {
    let mut git = Command::new("git");
    // Those that a hook of git leaves point to the repository of the hook.
    git.args(["init", "--quiet"]).current_dir(folder).env_remove("GIT_DIR").env_remove("GIT_WORK_TREE");
    let output = git.stdin(Stdio::null()).output().map_err(|error| format!("cannot run `git`: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
}

/// The name of a project in an existing folder: that of the folder, with what a name cannot have as hyphens.
pub(super) fn name_of(folder: &Path) -> String {
    let given = folder.file_name().and_then(|name| name.to_str()).unwrap_or(UNNAMED).to_lowercase();
    let words: Vec<&str> = given.split(|c: char| !c.is_ascii_alphanumeric()).filter(|word| !word.is_empty()).collect();
    let name = words.join("-");
    if is_name(&name) { name } else { UNNAMED.to_owned() }
}

/// Writes files that do not exist; the one that cannot be written when there is one.
pub(super) fn write(folder: &Path, files: &[(&str, String)]) -> Result<(), (PathBuf, io::Error)> {
    fs::create_dir_all(folder).map_err(|error| (folder.to_path_buf(), error))?;
    for (path, text) in files {
        let path = folder.join(path);
        let parent = path.parent().unwrap_or(folder);
        fs::create_dir_all(parent)
            .and_then(|()| fs::File::create_new(&path))
            .and_then(|mut file| io::Write::write_all(&mut file, text.as_bytes()))
            .map_err(|error| (path.clone(), error))?;
    }
    Ok(())
}

fn cannot(path: &Path, error: &io::Error) -> Output {
    Output::error(&format!("cannot write `{}`: {error}", path.display()), exit::ENVIRONMENT)
}

fn wrong(invocation: &Invocation, message: String) -> Output {
    Output::usage(&UsageError { message, command: Some(invocation.command.name) })
}
