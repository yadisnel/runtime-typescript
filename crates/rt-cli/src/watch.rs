//! The files of a project that `rt` waits for: a check again each time one changes (`rt check --watch`), and what
//! `rt dev` builds again.

use std::collections::BTreeMap;
use std::fs::DirEntry;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use rt_project::project::{Project, ProjectError};

use crate::args::Invocation;
use crate::cmd::project;
use crate::commands::Output;

/// How often the files are looked at. A change shows sooner than a person looks from the editor to the terminal.
pub(crate) const PERIOD: Duration = Duration::from_millis(200);
/// The files a check reads.
const EXTENSIONS: [&str; 4] = ["ts", "tsx", "toml", "json"];
/// Those that an application is made of besides (`contracts/api-rt-dev.md`).
/// A collection may have its folder anywhere in the project.
const EXTENSIONS_OF_AN_APP: [&str; 6] = ["css", "sql", "md", "mdx", "yaml", "yml"];
/// The folders of an application whose files all count: a page may have any file beside its code.
const WHOLE: [&str; 2] = ["assets", "src"];
/// Folders with files that rt or other tools write. Those whose name starts with a point are left out too.
const WRITTEN: [&str; 3] = ["target", "dist", "node_modules"];

/// The files of some folders, each with when it changed and its length.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Files(BTreeMap<PathBuf, (Option<SystemTime>, u64)>);

impl Files {
    /// Looks at the folders.
    #[must_use]
    pub fn of(folders: &[PathBuf]) -> Self {
        Self::which(folders, &|path| has_extension(path, &EXTENSIONS))
    }

    /// The same with the files that only `rt dev` waits for.
    #[must_use]
    pub fn of_app(folders: &[PathBuf]) -> Self {
        let whole: Vec<PathBuf> = folders.iter().flat_map(|folder| WHOLE.map(|name| folder.join(name))).collect();
        Self::which(folders, &|path| {
            has_extension(path, &EXTENSIONS)
                || has_extension(path, &EXTENSIONS_OF_AN_APP)
                || (!is_of_editor(path) && whole.iter().any(|whole| path.starts_with(whole)))
        })
    }

    fn which(folders: &[PathBuf], counts: &dyn Fn(&Path) -> bool) -> Self {
        let entries = folders_within(folders).into_iter().flat_map(|folder| std::fs::read_dir(folder).into_iter());
        let paths = entries.flatten().flatten().map(|entry| entry.path()).filter(|path| counts(path));
        // A file removed meanwhile is one that is not there.
        let known = paths.filter_map(|path| {
            let about = path.metadata().ok().filter(|about| !about.is_dir())?;
            Some((path, (about.modified().ok(), about.len())))
        });
        Self(known.collect())
    }

    /// The paths of the files that are not as in `before`, with those that are gone.
    #[must_use]
    pub fn changed_since(&self, before: &Self) -> Vec<PathBuf> {
        let new = self.0.iter().filter(|(path, about)| before.0.get(*path) != Some(about)).map(|(path, _)| path);
        let gone = before.0.keys().filter(|path| !self.0.contains_key(*path));
        new.chain(gone).cloned().collect()
    }
}

/// Whether an editor keeps in `path` what is not saved.
fn is_of_editor(path: &Path) -> bool {
    path.file_name().is_some_and(|name| {
        let name = name.to_string_lossy();
        name.starts_with('.') || name.ends_with('~')
    })
}

fn has_extension(path: &Path, known: &[&str]) -> bool {
    path.extension().is_some_and(|extension| known.iter().any(|known| extension == *known))
}

/// `folders` with all those inside them whose files may be of a project.
pub(crate) fn folders_within(folders: &[PathBuf]) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = folders.to_vec();
    let mut next = 0;
    while let Some(folder) = all.get(next) {
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        let inside = entries.filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            !name.starts_with('.') && !WRITTEN.contains(&&*name) && entry.path().is_dir() && !goes_back(folder, entry)
        });
        let inside: Vec<PathBuf> = inside.map(|entry| entry.path()).collect();
        all.extend(inside);
        next += 1;
    }
    all
}

/// Whether an entry of `folder` is a link to a folder that has it inside, which would never end.
fn goes_back(folder: &Path, entry: &DirEntry) -> bool {
    let is_link = entry.file_type().is_ok_and(|kind| kind.is_symlink());
    is_link
        && entry
            .path()
            .canonicalize()
            .is_ok_and(|target| folder.canonicalize().is_ok_and(|folder| folder.starts_with(target)))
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

/// The folder of the project, also when its manifest is wrong.
///
/// # Errors
///
/// When there is no manifest.
pub(crate) fn project_folder(invocation: &Invocation) -> Result<PathBuf, ProjectError> {
    let manifest = Project::path(invocation.folder(), invocation.value("--manifest-path"))?;
    Ok(manifest.parent().map(Path::to_path_buf).unwrap_or_default())
}

/// The folder of the project and the others that a check reads. With a wrong manifest, only the first: it is where the
/// manifest is put right.
pub(crate) fn folders(invocation: &Invocation) -> Result<Vec<PathBuf>, ProjectError> {
    match project(invocation) {
        Ok(project) => Ok(project.folders()),
        Err(ProjectError::Wrong(..)) => project_folder(invocation).map(|folder| vec![folder]),
        Err(missing) => Err(missing),
    }
}
