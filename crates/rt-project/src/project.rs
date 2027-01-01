//! The project a command works on: its folder, its manifest and what the module graph needs to know of it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use rt_names::MANIFEST_FILE;
use rt_pkg::manifest::Local;
use rt_pkg::place::{Found, Place};
use rt_pkg::store;
pub use rt_pkg::trouble::Trouble as ProjectError;
use rt_pkg::wanted::Origin;
use rt_toml::tree::Value;
use rtc_diag::{Report, Source};
use rtc_resolve::boundaries::Boundaries;
use rtc_resolve::entries::{Entries, entries};
use rtc_resolve::provider::SourceProvider;
use rtc_resolve::rules::{Context, Dependency};

use crate::beacons::Beacons;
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

    /// The project as the packages see it.
    #[must_use]
    pub fn local(&self) -> Local {
        Local { folder: self.folder.clone(), manifest: self.manifest.packages.clone() }
    }

    /// Where its dependencies are: the project, or its workspace.
    ///
    /// # Errors
    ///
    /// When the manifest of the workspace, or that of a member, is wrong.
    pub fn place(&self) -> Result<Place, ProjectError> {
        Place::around(self.local())
    }

    /// The folders whose files a check of the project reads: its own, those of the packages given by their path, and its
    /// workspace. With a wrong manifest in one of them, those that the manifest of the project names.
    #[must_use]
    pub fn folders(&self) -> Vec<PathBuf> {
        let reached = |place: &Place| {
            let found = place.reached(&self.local(), None).ok()?.found.into_values();
            let workspace = place.workspace.as_ref().map(|workspace| workspace.root.folder.clone());
            Some(found.map(|found| found.folder).chain(workspace).collect::<Vec<_>>())
        };
        let packages = &self.manifest.packages;
        let named = packages.needs.iter().chain(&packages.dev_needs).filter_map(|(_, wanted)| match &wanted.origin {
            Origin::Path(path) => Some(self.folder.join(path)),
            _ => None,
        });
        let more = self.place().ok().as_ref().and_then(reached).unwrap_or_else(|| named.collect());
        let mut all: Vec<PathBuf> = [self.folder.clone()].into_iter().chain(more).collect();
        all.sort();
        // The files of a folder inside another are those of the other too.
        let inside = |folder: &PathBuf| all.iter().any(|other| other != folder && folder.starts_with(other));
        let mut kept: Vec<PathBuf> = all.iter().filter(|folder| !inside(folder)).cloned().collect();
        kept.dedup();
        kept
    }

    /// The folder with the lock, the cache and the files that the editors read: that of the project, or the root of its
    /// workspace.
    #[must_use]
    pub fn root(&self) -> PathBuf {
        self.place().map_or_else(|_| self.folder.clone(), |place| place.root)
    }

    /// Whether the project makes a program: it has a main module or routes. A package without them is only imported.
    #[must_use]
    pub fn is_program(&self) -> bool {
        self.folder.join("src/main.ts").is_file() || self.folder.join("src/routes").is_dir()
    }

    /// The boundaries that the imports of the project and of the members of its workspace keep.
    ///
    /// # Errors
    ///
    /// When the manifest of the workspace, or that of a member, is wrong.
    pub fn boundaries(&self) -> Result<Boundaries, ProjectError> {
        Ok(self.place()?.boundaries(&self.local()))
    }

    /// The names of the Rust crates that the project imports: those of `[crates]` and the dependencies with `crate`.
    fn crates(&self) -> BTreeSet<String> {
        let packages = &self.manifest.packages;
        let needs = packages.needs.iter().chain(&packages.dev_needs);
        let public = needs.filter(|(_, wanted)| wanted.origin == Origin::Crate).map(|(name, _)| name.clone());
        public.chain(self.manifest.names("crates").into_iter().map(str::to_owned)).collect()
    }

    /// The project for the program of its tests, which nobody else hears of: neither the processes that share its cache
    /// and its jobs, nor the CDN, nor who takes its errors and its traces.
    #[must_use]
    pub fn alone(&self) -> Self {
        let manifest = TOLD.iter().fold(self.manifest.clone(), |left, key| left.without(key));
        Self { folder: self.folder.clone(), manifest }
    }

    /// What the module graph needs to know of the project.
    ///
    /// # Errors
    ///
    /// The manifest of a dependency that is wrong or missing.
    pub fn context(&self) -> Result<Context, ProjectError> {
        let packages = &self.manifest.packages;
        let named: BTreeSet<&String> = packages.needs.iter().chain(&packages.dev_needs).map(|(name, _)| name).collect();
        let reached = self.place()?.reached(&self.local(), store::user_cache().as_deref())?;
        let hidden = reached.found.keys().chain(&reached.missing).filter(|name| !named.contains(name));
        let hidden = hidden.cloned().collect();
        let mut dependencies = BTreeMap::new();
        for (name, found) in reached.found {
            dependencies.insert(name, dependency(found)?);
        }
        let real = |folder: &Path| folder.canonicalize().ok();
        let std = real(&self.toolchain().join("std"));
        Ok(Context {
            project: disk::text(&self.folder).unwrap_or_default(),
            toolchain: disk::text(&self.toolchain()).unwrap_or_default(),
            is_std: std.is_some() && std == real(&self.folder),
            of_application: self.of_application(),
            rtx: self.manifest.on("features.rtx"),
            is_static: false,
            dependencies,
            hidden,
            missing: reached.missing,
            crates: self.crates(),
        })
    }

    /// The modules that an application of the project imports without a word: the metrics that the server gives,
    /// the span of each request, the reports of errors, the Web Vitals, who
    /// else hears of the tags of the cache that change, and the server that says which process does a
    /// job.
    fn of_application(&self) -> Vec<&'static str> {
        if self.is_library() {
            return Vec::new();
        }
        let is_kept = |path: &str| self.manifest.get(path) != Some(&Value::Boolean(false));
        let beacons = Beacons::of(&self.manifest);
        let backend = self.manifest.text("cache.backend");
        let leader = self.manifest.text("jobs.leader");
        let all = [
            ("rt:metrics", is_kept("observability.metrics")),
            ("rt:trace/server", is_kept("observability.traces")),
            ("rt:trace/report", beacons.has_errors),
            ("rt:trace/client_errors", beacons.has_errors),
            ("rt:metrics/vitals", beacons.sample.is_some()),
            ("rt:cache/redis", backend == "redis"),
            ("rt:cache/nats", backend == "nats"),
            ("rt:cache/purge", self.manifest.get("cache.cdn_purge").is_some()),
            ("rt:http/jobs_database", leader == "database"),
            ("rt:http/jobs_redis", leader == "redis"),
            ("rt:http/jobs_nats", leader == "nats"),
        ];
        all.into_iter().filter_map(|(module, is_there)| is_there.then_some(module)).collect()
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

    /// The files that the project exports as a package, by the name another one imports each with: `.` or `./<path>`.
    #[must_use]
    pub fn exports(&self) -> BTreeMap<String, String> {
        exports(&self.manifest)
    }

    /// The entry points of the project, the files it exports as a package among them.
    #[must_use]
    pub fn entries(&self, files: &dyn SourceProvider, context: &Context) -> Entries {
        let mut found = entries(files, &context.project);
        let exports: Vec<String> = exports(&self.manifest).into_values().collect();
        found.add_exports(files, &context.project, &exports);
        found.check_hosts(&self.manifest.texts("routing.hosts"));
        found
    }
}

fn unreadable(path: &Path, error: &std::io::Error) -> ProjectError {
    ProjectError::Missing(format!("cannot read `{}`: {error}", path.display()))
}

/// The keys that say who else hears of what a program does.
const TOLD: [&str; 5] =
    ["cache.backend", "cache.cdn_purge", "jobs.leader", "observability.errors.endpoint", "telemetry.otlp_endpoint"];

/// What only the standard library exports: the names of the functions of the runtime.
const LIBRARY_ONLY: &str = "./lang/native";

/// A package on this machine, with the files its manifest exports.
fn dependency(found: Found) -> Result<Dependency, ProjectError> {
    let path = found.folder.join(MANIFEST_FILE);
    let shown = path.display().to_string();
    let text = std::fs::read_to_string(&path).map_err(|error| unreadable(&path, &error))?;
    let manifest = manifest::read(&text, 0)
        .map_err(|found| ProjectError::Wrong(Report::new(found), vec![Source::project(shown, text.clone())]))?;
    let folder = disk::text(&found.folder).unwrap_or_default();
    Ok(Dependency { folder, exports: exports(&manifest), needs: found.needs })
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

/// The folder of the toolchain, which holds `bin/rt` and `std/`, also when another `rt` has taken the place of this one:
/// Linux gives then the path that this one had, with a mark in the name of its file.
pub fn toolchain() -> PathBuf {
    let program = std::env::current_exe().unwrap_or_default();
    let program = program.canonicalize().unwrap_or(program);
    program.ancestors().nth(2).map(Path::to_path_buf).unwrap_or_default()
}
