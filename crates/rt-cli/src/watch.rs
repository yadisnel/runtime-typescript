//! Doing a check again each time a file of the project changes (`rt check --watch`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use rt_project::project::{Project, ProjectError};

use crate::args::Invocation;
use crate::cmd::project;
use crate::commands::Output;

/// How often the files are looked at. A change shows sooner than a person looks from the editor to the terminal.
const PERIOD: Duration = Duration::from_millis(200);
/// The files a check reads.
const EXTENSIONS: [&str; 4] = ["ts", "tsx", "toml", "json"];
/// Folders with files that rt or other tools write. Those whose name starts with a point are left out too.
const WRITTEN: [&str; 3] = ["target", "dist", "node_modules"];

/// The files of some folders, each with when it changed and its length.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Files(BTreeMap<PathBuf, (Option<SystemTime>, u64)>);

impl Files {
    /// Looks at the folders.
    #[must_use]
    pub fn of(folders: &[PathBuf]) -> Self {
        let mut files = Self::default();
        for folder in folders {
            files.add(folder);
        }
        files
    }

    fn add(&mut self, folder: &Path) {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let (path, name) = (entry.path(), entry.file_name());
            let name = name.to_string_lossy();
            if path.is_dir() {
                if !name.starts_with('.') && !WRITTEN.contains(&&*name) {
                    self.add(&path);
                }
            } else if path.extension().is_some_and(|extension| EXTENSIONS.iter().any(|known| extension == *known)) {
                // A file removed meanwhile is one that is not there.
                if let Ok(about) = path.metadata() {
                    self.0.insert(path, (about.modified().ok(), about.len()));
                }
            }
        }
    }
}

/// Runs `check` and prints what it gives, now and after each change, until the project is gone or nobody reads.
pub fn repeat(invocation: &Invocation, check: impl Fn() -> Output) -> Output {
    let quiet = invocation.has("--quiet");
    loop {
        // The files are looked at before the check, so a change made while it runs is not lost.
        let folders = match folders(invocation) {
            Ok(folders) => folders,
            Err(error) => return crate::cmd::check::without_project(invocation, error),
        };
        let before = Files::of(&folders);
        let mut output = check();
        if !quiet {
            output.err.push_str("waiting for changes\n");
        }
        if output.print().is_err() {
            return Output::default();
        }
        while Files::of(&folders) == before {
            std::thread::sleep(PERIOD);
        }
    }
}

/// The folder of the project and those of the dependencies given by their path. With a wrong manifest, only the
/// first: it is where the manifest is put right.
fn folders(invocation: &Invocation) -> Result<Vec<PathBuf>, ProjectError> {
    match project(invocation) {
        Ok(project) => Ok([project.folder.clone()].into_iter().chain(project.dependency_folders()).collect()),
        Err(ProjectError::Wrong(..)) => Ok(Project::path(invocation.folder(), invocation.value("--manifest-path"))?
            .parent()
            .map(Path::to_path_buf)
            .into_iter()
            .collect()),
        Err(missing) => Err(missing),
    }
}
