//! `rt doc`: the documentation of the public API of the project (062 FR-001).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{fs, io};

use rt_doc::package::Package;
use rt_doc::{html, json, llms};
use rt_project::project::Project;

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
    let package = Package::of(&project, invocation.has("--private"));
    let warnings = package.warnings.iter().map(|warning| format!("warning: {warning}\n")).collect::<Vec<_>>().concat();
    if package.modules.is_empty() {
        let output = Output::error("the project exports nothing to document", exit::FAILURE);
        return Output { err: warnings + &output.err, ..output };
    }
    let output = made(invocation, &project, &package);
    Output { err: warnings + &output.err, ..output }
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
    Output::note(format!("documentation of {} modules in {}\n", package.modules.len(), first.display()))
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
