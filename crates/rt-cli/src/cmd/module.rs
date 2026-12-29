//! `rt module new`: a member of the workspace in the shape that a template gives (059 FR-018).

use std::path::{Component, Path, PathBuf};
use std::{fs, io};

use rt_names::MANIFEST_FILE;
use rt_pkg::edit;
use rt_pkg::lock::quoted;
use rt_pkg::manifest::Local;
use rt_pkg::name::{NAME_RULE, is_name, parts};
use rt_pkg::place::Place;
use rt_project::project::ProjectError;
use rt_project::templates::{HEXAGONAL, MODULES, module};
use rt_project::tsconfig;
use rtc_resolve::glob::matches;

use crate::args::{Invocation, UsageError};
use crate::cmd::check::without_project;
use crate::cmd::new::write;
use crate::cmd::project;
use crate::commands::{Output, exit};

/// The folder of the modules when nobody names one.
const FOLDER: &str = "modules";
const TSCONFIG: &str = "tsconfig.json";

/// Creates a module.
pub fn run(invocation: &Invocation) -> Output {
    let usage = |message: String| Output::usage(&UsageError { message, command: Some(invocation.command.name) });
    let [action, name] = invocation.arguments.as_slice() else {
        return usage("`rt module` does one thing: `rt module new <name>`".to_owned());
    };
    if action != "new" {
        return usage(format!("`rt module` has no action `{action}`: use `rt module new <name>`"));
    }
    if !is_name(name) {
        return usage(format!("`{name}` cannot name a package; {NAME_RULE}"));
    }
    let template = invocation.value("--template").unwrap_or(HEXAGONAL);
    let Some(files) = module(template, name) else {
        let names: Vec<&str> = MODULES.iter().map(|(name, _)| *name).collect();
        return usage(format!("`--template` is one of {}, not `{template}`", names.join(", ")));
    };
    let into: PathBuf = Path::new(invocation.value("--into").unwrap_or(FOLDER))
        .components()
        .filter(|part| *part != Component::CurDir)
        .collect();
    if !into.components().all(|part| matches!(part, Component::Normal(_))) {
        return usage("`--into` is a folder inside the workspace".to_owned());
    }
    let place = match project(invocation).and_then(|project| project.place()) {
        Ok(place) => place,
        Err(error) => return without_project(invocation, error),
    };
    let folder = into.join(parts(name).1);
    match created(&place, &folder, name, &files) {
        Ok(()) if invocation.has("--quiet") => Output::default(),
        Ok(()) => Output::note(format!("created `{name}` in `{}` with the template `{template}`\n", folder.display())),
        Err(Refusal::Project(error)) => without_project(invocation, error),
        Err(Refusal::Disk(path, error)) => {
            Output::error(&format!("cannot write `{}`: {error}", path.display()), exit::ENVIRONMENT)
        }
    }
}

/// Why there is no new module.
enum Refusal {
    Project(ProjectError),
    Disk(PathBuf, io::Error),
}

fn refused(message: String) -> Refusal {
    Refusal::Project(ProjectError::Missing(message))
}

/// Writes the module and names it in the workspace.
fn created(place: &Place, folder: &Path, name: &str, files: &[(&str, String)]) -> Result<(), Refusal> {
    if place.roots.iter().map(Local::name).any(|other| other == name) {
        return Err(refused(format!("the workspace has a package `{name}` already")));
    }
    let target = place.root.join(folder);
    if fs::read_dir(&target).is_ok_and(|mut entries| entries.next().is_some()) {
        return Err(refused(format!("the folder `{}` is not empty", folder.display())));
    }
    let path = place.root.join(MANIFEST_FILE);
    let text = fs::read_to_string(&path).map_err(|error| Refusal::Disk(path.clone(), error))?;
    let shown: Vec<String> = folder.iter().map(|part| part.to_string_lossy().into_owned()).collect();
    let shown = shown.join("/");
    let new = with_member(place, &text, &shown).map_err(refused)?;
    write(&target, files).map_err(|(path, error)| Refusal::Disk(path, error))?;
    if new != text {
        fs::write(&path, new).map_err(|error| Refusal::Disk(path, error))?;
    }
    let path = place.root.join(TSCONFIG);
    let exports =
        [(name.to_owned(), "src/mod.ts".to_owned()), (format!("{name}/testing"), "src/testing.ts".to_owned())];
    let config = fs::read_to_string(&path).ok();
    if let Some(new) = config.and_then(|text| tsconfig::with_member(&text, &shown, &exports)) {
        fs::write(&path, new).map_err(|error| Refusal::Disk(path, error))?;
    }
    Ok(())
}

/// The manifest of the root with the folder among the members: a pattern that takes it is enough.
fn with_member(place: &Place, text: &str, folder: &str) -> Result<String, String> {
    let table = place.workspace.as_ref().and_then(|workspace| workspace.root.manifest.workspace.as_ref());
    let members = table.map(|table| table.members.clone()).unwrap_or_default();
    if table.is_some_and(|table| table.exclude.iter().any(|pattern| matches(pattern, folder))) {
        return Err(format!("`[workspace] exclude` leaves out `{folder}`"));
    }
    if members.iter().any(|pattern| matches(pattern, folder)) {
        return Ok(text.to_owned());
    }
    // The first module of a folder brings those that come after it.
    let parent = folder.rsplit_once('/').map(|(parent, _)| format!("{parent}/*"));
    let more = parent.unwrap_or_else(|| folder.to_owned());
    let all: Vec<String> = members.iter().chain([&more]).map(|pattern| quoted(pattern)).collect();
    edit::set(text, &["workspace"], "members", &format!("[{}]", all.join(", ")))
}
