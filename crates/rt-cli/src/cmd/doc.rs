//! `rt doc`: the documentation of the public API of the project.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{fs, io};

use rt_doc::openapi::Document;
use rt_doc::package::Package;
use rt_doc::{html, json, llms};
use rt_project::analysis::Analysis;
use rt_project::operations::operations;
use rt_project::project::Project;
use rtc_diag::{Report, Severity, terminal};

use crate::args::Invocation;
use crate::cmd::check::without_project;
use crate::cmd::project;
use crate::commands::{Output, exit};

/// Where the documentation goes without `--out`, in the folder of the project.
const FOLDER: &str = ".rt/doc";
/// The file of `--json` in the folder of `--out`.
const JSON: &str = "doc.json";
/// What opens a page.
const OPENER: &str = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };

/// Writes the documentation.
pub fn run(invocation: &Invocation) -> Output {
    let project = match project(invocation) {
        Ok(project) => project,
        Err(error) => return without_project(invocation, error),
    };
    if invocation.has("--openapi") {
        return openapi(invocation, &project);
    }
    let package = Package::of(&project, invocation.has("--private"));
    let warnings = told(&package.warnings);
    if package.modules.is_empty() {
        let output = Output::error("the project exports nothing to document", exit::FAILURE);
        return Output { err: warnings + &output.err, ..output };
    }
    let output = made(invocation, &project, &package);
    Output { err: warnings + &output.err, ..output }
}

fn told(warnings: &[String]) -> String {
    let lines: Vec<String> = warnings.iter().map(|warning| format!("warning: {warning}\n")).collect();
    lines.concat()
}

/// Prints the `OpenAPI` document of the project, or writes it in the file of `--out`. Code with errors has no types to say.
fn openapi(invocation: &Invocation, project: &Project) -> Output {
    let operations = match operations(project) {
        Ok(operations) => operations,
        Err(error) => return without_project(invocation, error),
    };
    let Analysis { found, sources, .. } = &operations.analysis;
    if found.iter().any(|one| one.severity == Severity::Error) {
        let shown = terminal::render(&Report::new(found.clone()), sources, false);
        return Output { err: shown, code: exit::FAILURE, ..Output::default() };
    }
    let Document { text, warnings } = rt_doc::openapi::openapi(project, &operations);
    let text = text + "\n";
    let output = match invocation.value("--out").map(|out| invocation.folder().join(out)) {
        None => Output::text(text),
        Some(file) => match fs::write(&file, text) {
            Ok(()) => Output::note(format!("OpenAPI document in {}\n", file.display())),
            Err(error) => Output::error(&format!("cannot write `{}`: {error}", file.display()), exit::ENVIRONMENT),
        },
    };
    Output { err: told(&warnings) + &output.err, ..output }
}

fn made(invocation: &Invocation, project: &Project, package: &Package) -> Output {
    let asked = invocation.value("--out").map(|out| invocation.folder().join(out));
    if invocation.has("--json") && asked.is_none() {
        return Output::text(json::json(package) + "\n");
    }
    let folder = asked.unwrap_or_else(|| project.folder.join(FOLDER));
    let files = files(invocation, package);
    if let Err(error) = write(&folder, &files) {
        return Output::error(&format!("cannot write in `{}`: {error}", folder.display()), exit::ENVIRONMENT);
    }
    let Some((first, _)) = files.first() else { return Output::default() };
    let first = folder.join(first);
    if invocation.has("--open") && !opened(&first) {
        return Output::error(&format!("`{OPENER}` cannot open `{}`", first.display()), exit::ENVIRONMENT);
    }
    let count = package.modules.len();
    let noun = if count == 1 { "module" } else { "modules" };
    Output::note(format!("documentation of {count} {noun} in {}\n", first.display()))
}

/// What the command writes, by its name in the folder; the first one is what somebody opens.
fn files(invocation: &Invocation, package: &Package) -> Vec<(String, String)> {
    if invocation.has("--json") {
        return vec![(JSON.to_owned(), json::json(package) + "\n")];
    }
    if invocation.has("--llms") {
        return vec![(llms::INDEX.to_owned(), llms::index(package)), (llms::FULL.to_owned(), llms::full(package))];
    }
    html::pages(package)
}

fn write(folder: &Path, files: &[(String, String)]) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    files.iter().try_for_each(|(name, text)| fs::write(folder.join(name), text))
}

fn opened(page: &PathBuf) -> bool {
    let status = Command::new(OPENER).arg(page).stdout(Stdio::null()).stderr(Stdio::null()).status();
    status.is_ok_and(|status| status.success())
}
