//! The project a command works on: its folder, its manifest and what the module graph needs to know of it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rt_names::MANIFEST_FILE;
use rt_toml::tree::Value;
use rtc_diag::{Report, Source};
use rtc_resolve::entries::{Entries, entries};
use rtc_resolve::provider::SourceProvider;
use rtc_resolve::rules::{Context, Dependency};

use crate::disk;
use crate::manifest::{self, Manifest};

/// A project with a right manifest.
#[derive(Clone, Debug)]
pub struct Project {
    /// Its folder, after links.
    pub folder: PathBuf,
    /// Its manifest.
    pub manifest: Manifest,
}

/// Why there is no project to work on.
#[derive(Debug)]
pub enum ProjectError {
    /// There is no manifest, or it cannot be read.
    Missing(String),
    /// The manifest has something wrong.
    Wrong(Report, Vec<Source>),
}

impl Project {
    /// The project around a folder: the one of the nearest `rt.toml` from it up, or of the manifest at `manifest`, a path
    /// from that folder.
    ///
    /// # Errors
    ///
    /// When there is no manifest or it is wrong.
    pub fn find(folder: &Path, manifest: Option<&str>) -> Result<Self, ProjectError> {
        let path = Self::path(folder, manifest)?;
        let text = std::fs::read_to_string(&path).map_err(|error| unreadable(&path, &error))?;
        Self::of(&path, &text)
    }

    /// The project of a manifest with this text, whose path is after links.
    ///
    /// # Errors
    ///
    /// When the manifest is wrong.
    pub fn of(path: &Path, text: &str) -> Result<Self, ProjectError> {
        let manifest = manifest::read(text, 0).map_err(|found| {
            ProjectError::Wrong(Report::new(found), vec![Source::project(MANIFEST_FILE, text.to_owned())])
        })?;
        let folder = path.parent().map(Path::to_path_buf).unwrap_or_default();
        Ok(Self { folder, manifest })
    }

    /// The manifest that [`find`](Self::find) reads, after links.
    ///
    /// # Errors
    ///
    /// When there is none.
    pub fn path(folder: &Path, manifest: Option<&str>) -> Result<PathBuf, ProjectError> {
        let path = match manifest {
            Some(path) => folder.join(path),
            None => nearest(folder)?,
        };
        path.canonicalize().map_err(|error| unreadable(&path, &error))
    }

    /// The names of the packages the manifest declares, those for development included.
    fn dependency_names(&self) -> impl Iterator<Item = &str> {
        let names = self.manifest.names("dependencies").into_iter().chain(self.manifest.names("dev-dependencies"));
        names.filter(|name| *name != "policy")
    }

    /// The folders of the dependencies given by their path.
    pub fn dependency_folders(&self) -> impl Iterator<Item = PathBuf> {
        self.dependency_names().filter_map(|name| self.path_of(name))
    }

    /// The packages of the program given by their path, each with its name and the path as the manifest writes it. Those
    /// that are only for development are not in it.
    pub fn packages_by_path(&self) -> impl Iterator<Item = (&str, &str)> {
        let names = self.manifest.names("dependencies").into_iter().filter(|name| *name != "policy");
        names.filter_map(|name| Some((name, self.path_in("dependencies", name)?)))
    }

    /// What the module graph needs to know of the project.
    ///
    /// # Errors
    ///
    /// The manifest of a dependency that is wrong or missing.
    pub fn context(&self) -> Result<Context, ProjectError> {
        let names = |path: &str| self.manifest.names(path).into_iter().map(str::to_owned);
        let mut dependencies = BTreeMap::new();
        for name in self.dependency_names() {
            if let Some(folder) = self.path_of(name) {
                dependencies.insert(name.to_owned(), dependency(&folder)?);
            }
        }
        Ok(Context {
            project: disk::text(&self.folder).unwrap_or_default(),
            toolchain: disk::text(&self.toolchain()).unwrap_or_default(),
            rtx: self.manifest.on("features.rtx"),
            dependencies,
            crates: names("crates").collect(),
        })
    }

    /// The folder with the `std/` that the project imports as `rt:*`: the one of the program, or the one above the
    /// project when it is that library, which imports the modules it is made of.
    fn toolchain(&self) -> PathBuf {
        self.folder.parent().filter(|_| self.is_library()).map_or_else(toolchain, Path::to_path_buf)
    }

    /// Whether the project is the standard library.
    #[must_use]
    pub fn is_library(&self) -> bool {
        self.folder.ends_with("std") && exports(&self.manifest).contains_key(LIBRARY_ONLY)
    }

    /// The entry points of the project, the files it exports as a package among them.
    #[must_use]
    pub fn entries(&self, files: &dyn SourceProvider, context: &Context) -> Entries {
        let mut found = entries(files, &context.project);
        let exports: Vec<String> = exports(&self.manifest).into_values().collect();
        found.add_exports(files, &context.project, &exports);
        found
    }

    /// The folder of a dependency given by its path.
    fn path_of(&self, name: &str) -> Option<PathBuf> {
        let path = self.path_in("dependencies", name).or_else(|| self.path_in("dev-dependencies", name))?;
        Some(self.folder.join(path))
    }

    /// The path that a table of the manifest gives for a dependency.
    fn path_in(&self, table: &str, name: &str) -> Option<&str> {
        let Some(Value::Table(all)) = self.manifest.get(table) else { return None };
        let Value::Table(source) = &all.get(name)?.value else { return None };
        match &source.get("path")?.value {
            Value::String(path) => Some(path),
            _ => None,
        }
    }
}

fn unreadable(path: &Path, error: &std::io::Error) -> ProjectError {
    ProjectError::Missing(format!("cannot read `{}`: {error}", path.display()))
}

/// What only the standard library exports: the names of the functions of the runtime.
const LIBRARY_ONLY: &str = "./lang/native";

/// A dependency in a folder, with the files its manifest exports.
fn dependency(folder: &Path) -> Result<Dependency, ProjectError> {
    let path = folder.join(MANIFEST_FILE);
    let shown = path.display().to_string();
    let text = std::fs::read_to_string(&path)
        .map_err(|error| ProjectError::Missing(format!("cannot read `{shown}`: {error}")))?;
    let manifest = manifest::read(&text, 0)
        .map_err(|found| ProjectError::Wrong(Report::new(found), vec![Source::project(shown, text.clone())]))?;
    let folder = folder.canonicalize().ok().as_deref().and_then(disk::text).unwrap_or_default();
    Ok(Dependency { folder, exports: exports(&manifest) })
}

/// The files a manifest exports, by the name other packages import them with.
fn exports(manifest: &Manifest) -> BTreeMap<String, String> {
    let Some(Value::Table(all)) = manifest.get("package.exports") else { return BTreeMap::new() };
    let file = |key: &str| match &all.get(key)?.value {
        Value::String(file) => Some((key.to_owned(), file.clone())),
        _ => None,
    };
    manifest.names("package.exports").into_iter().filter_map(file).collect()
}

/// The nearest `rt.toml` from `start` up.
fn nearest(start: &Path) -> Result<PathBuf, ProjectError> {
    let folder = start
        .canonicalize()
        .map_err(|error| ProjectError::Missing(format!("cannot open the folder `{}`: {error}", start.display())))?;
    folder.ancestors().map(|folder| folder.join(MANIFEST_FILE)).find(|path| path.is_file()).ok_or_else(|| {
        ProjectError::Missing(format!(
            "there is no `{MANIFEST_FILE}` in `{}` or in the folders above it",
            folder.display()
        ))
    })
}

/// The folder of the toolchain, which holds `bin/rt` and `std/`.
pub fn toolchain() -> PathBuf {
    let program = std::env::current_exe().and_then(std::fs::canonicalize).unwrap_or_default();
    program.ancestors().nth(2).map(Path::to_path_buf).unwrap_or_default()
}
