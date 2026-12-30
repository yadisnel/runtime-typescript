//! The project that the server is of, read again in each call: an agent changes its files between one and the next.

use std::fmt;
use std::path::PathBuf;

use rt_json_core::Value;
use rt_project::disk::Disk;
use rt_project::project::{Project, ProjectError};
use rtc_diag::terminal;
use rtc_resolve::routes::Route;

/// What a build gave.
#[derive(Clone, Debug, Default)]
pub struct Built {
    /// Whether there is an executable.
    pub ok: bool,
    /// The diagnostics, in the form of `contracts/json-format.md` of 016.
    pub diagnostics: Vec<Value>,
    /// What else the build says: the path of the executable, or why there is none.
    pub said: String,
}

/// Builds the project, for its publication when the argument is `true`. `rt build` is a command of the program that has
/// this server, which gives it here.
pub type Build = Box<dyn Fn(bool) -> Built + Send + Sync>;

/// The tests that an agent asks for: those of some files, or whose name a pattern finds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    /// The pattern.
    pub filter: Option<String>,
    /// The files or the folders, from that of the project.
    pub paths: Vec<String>,
}

/// Runs the tests and gives the report of `rt test --json`; when there is none, why. The command of the program does it.
pub type Test = Box<dyn Fn(&Asked) -> Result<Value, String> + Send + Sync>;

/// A request for a route.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RouteCall {
    /// Its method.
    pub method: String,
    /// Its path, with its query, or a whole URL for the routes of a host.
    pub path: String,
    /// Its body.
    pub body: Option<String>,
    /// Its headers.
    pub headers: Vec<(String, String)>,
}

/// Sends a request to the application in the test server of 055 and gives its status, its headers and its body; else, why
/// it cannot.
pub type CallRoute = Box<dyn Fn(&RouteCall) -> Result<Value, String> + Send + Sync>;

/// Looks for packages in the registry of the project, by some words, and gives what `rt_registry_search` does; else, why
/// it cannot.
pub type Search = Box<dyn Fn(&str) -> Result<Value, String> + Send + Sync>;

/// Where the server works.
pub struct Host {
    /// The folder where it started.
    pub folder: PathBuf,
    /// The manifest of `--manifest-path`; without it, that of the nearest folder that has one.
    pub manifest: Option<String>,
    /// The folder of the toolchain, which holds `std/`.
    pub toolchain: PathBuf,
    /// What builds the project.
    pub build: Build,
    /// What runs its tests.
    pub test: Test,
    /// What calls its routes.
    pub route: CallRoute,
    /// What looks for packages.
    pub search: Search,
}

impl fmt::Debug for Host {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Host").field("folder", &self.folder).field("manifest", &self.manifest).finish_non_exhaustive()
    }
}

/// Why a project cannot be worked on, for who has to correct it.
#[must_use]
pub fn why(error: &ProjectError) -> String {
    match error {
        ProjectError::Missing(why) => why.clone(),
        ProjectError::Wrong(report, sources) => terminal::render(report, sources, false),
    }
}

impl Host {
    /// The project, with its manifest as it is now.
    ///
    /// # Errors
    ///
    /// When there is no manifest or it is wrong.
    pub fn project(&self) -> Result<Project, ProjectError> {
        Project::find(&self.folder, self.manifest.as_deref())
    }

    /// The routes of the project, in the order they are tried.
    ///
    /// # Errors
    ///
    /// Why the project cannot be read.
    pub fn routes(&self) -> Result<(Project, Vec<Route>), String> {
        let project = self.project().map_err(|error| why(&error))?;
        let context = project.context().map_err(|error| why(&error))?;
        let routes = project.entries(&Disk, &context).routes;
        Ok((project, routes))
    }
}
