//! The crates that a project names, and those that rt writes for its C libraries.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use rt_names::MANIFEST_FILE;
use rt_pkg::lock::quoted;
use rt_pkg::wanted::{Origin, Wanted};
use rt_project::project::{Project, ProjectError, toolchain};
use rt_toml::tree::Value;
use rtc_diag::{Code, Report, Source, Span};
use rtc_ffi::decl::{self, Library};

use super::{LIBRARY, digits, write, wrong};

/// A crate that a project names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Need {
    /// In a folder of this machine.
    Path(PathBuf),
    /// In the registry of Rust, with the versions that fit.
    Version(String),
}

/// The folder with the declarations of the C libraries, and with the archives that the project brings.
pub(super) const NATIVE: &str = "native";
/// The folder of the crates that call the C libraries, from that of the project.
pub(super) const CALLERS: &str = ".rt/c";

/// Refuses the native code that `[security]` does not allow (056 FR-010).
fn allowed<'n>(project: &Project, what: &str, names: impl Iterator<Item = &'n String>) -> Result<(), ProjectError> {
    let (manifest, mut found) = (&project.manifest, Vec::new());
    let list = manifest.texts("security.native_allow");
    for name in names {
        let message = match manifest.text("security.native") {
            "deny" => format!("the project does not allow native code, and it has the {what} `{name}`"),
            "allow-list" if !list.contains(&name.as_str()) => {
                format!("`security.native_allow` does not have the {what} `{name}`")
            }
            _ => continue,
        };
        found.push(Code::FfiNativeDenied.diagnostic(message));
    }
    if found.is_empty() { Ok(()) } else { Err(ProjectError::Wrong(Report::new(found), Vec::new())) }
}

/// The crates that a manifest names: those of `[crates]`, and the dependencies with `crate`.
pub(super) fn needs(project: &Project) -> Result<BTreeMap<String, Need>, ProjectError> {
    let mut all = BTreeMap::new();
    if let Some(Value::Table(table)) = project.manifest.get("crates") {
        for (key, item) in table.iter() {
            let refuse = |why: String| wrong(Code::ProjectManifest.diagnostic(format!("`crates.{}` {why}", key.name)));
            let need = match Wanted::of(&item.value).map_err(refuse)? {
                Wanted { origin: Origin::Path(path), .. } => Need::Path(project.folder.join(path)),
                Wanted { origin: Origin::Crate, requirement } => Need::Version(requirement.text),
                _ => return Err(refuse("has neither `path` nor `crate`".to_owned())),
            };
            all.insert(key.name.clone(), need);
        }
    }
    let packages = &project.manifest.packages;
    for (name, wanted) in packages.needs.iter().chain(&packages.dev_needs) {
        if wanted.origin == Origin::Crate {
            all.insert(name.clone(), Need::Version(wanted.requirement.text.clone()));
        }
    }
    allowed(project, "crate", all.keys())?;
    Ok(all)
}

/// The C libraries that the project declares, by the name of the crate that calls each one.
pub(super) fn libraries(project: &Project) -> Result<BTreeMap<String, Library>, ProjectError> {
    let entries = fs::read_dir(project.folder.join(NATIVE)).into_iter().flatten().flatten();
    let mut names: Vec<String> = entries.map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.retain(|name| name.ends_with(".d.ts"));
    names.sort();
    // Two members of a workspace may declare the same library, each with its functions.
    let root = project.root();
    let from_root = project.folder.strip_prefix(&root).unwrap_or(&project.folder);
    let member = if from_root == Path::new("") { String::new() } else { format!("{}-", digits(from_root)) };
    let mut all = BTreeMap::new();
    for name in names {
        let path = project.folder.join(NATIVE).join(&name);
        let text = fs::read_to_string(&path)
            .map_err(|error| ProjectError::Missing(format!("cannot read `{}`: {error}", path.display())))?;
        let source = || vec![Source::project(format!("{NATIVE}/{name}"), text.clone())];
        let read = decl::read(&text).map_err(|error| {
            let code = if error.is_type { Code::FfiUnsupportedType } else { Code::FfiDeclaration };
            let offset = |at: usize| u32::try_from(at).unwrap_or(u32::MAX);
            let span = Span { file: 0, start: offset(error.at.start), end: offset(error.at.end) };
            ProjectError::Wrong(Report::new(vec![code.diagnostic(error.message).at(span, "")]), source())
        })?;
        for library in read {
            let caller = format!("rt-c-{member}{}", library.name);
            let message = format!("`c:{}` is declared twice", library.name);
            if all.insert(caller, library).is_some() {
                let found = Code::FfiDeclaration.diagnostic(message).at(Span { file: 0, start: 0, end: 0 }, "");
                return Err(ProjectError::Wrong(Report::new(vec![found]), source()));
            }
        }
    }
    allowed(project, "C library", all.values().map(|library| &library.name))?;
    Ok(all)
}

/// The crates of a project with those of its C libraries, which this writes.
fn whole(project: &Project) -> Result<BTreeMap<String, Need>, ProjectError> {
    let mut all = needs(project)?;
    for (name, library) in libraries(project)? {
        let folder = project.folder.join(CALLERS).join(&library.name);
        let manifest = format!(
            "[package]\nname = {}\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[lib]\npath = \"lib.rs\"\n\n\
             [dependencies]\nrt = {}\n",
            quoted(&name),
            quoted(env!("CARGO_PKG_VERSION"))
        );
        write(&folder.join("Cargo.toml"), &manifest)?;
        write(&folder.join("lib.rs"), &decl::source(&library))?;
        all.insert(name, Need::Path(folder));
    }
    Ok(all)
}

/// The crates of the project, or of every member of its workspace: one lock says the versions of all.
pub(super) fn shared(project: &Project) -> Result<BTreeMap<String, Need>, ProjectError> {
    let place = project.place()?;
    let mut all: BTreeMap<String, Need> = BTreeMap::new();
    for local in &place.roots {
        let member = if local.folder == project.folder {
            whole(project)?
        } else {
            whole(&Project::find(&local.folder, Some(MANIFEST_FILE))?)?
        };
        for (name, need) in member {
            if all.get(&name).is_some_and(|other| *other != need) {
                let message = format!("two members of the workspace name different crates `{name}`");
                let help = "Give both the same `path` or the same version: a program has one crate of each name.";
                return Err(wrong(Code::DepConflict.diagnostic(message).help(help)));
            }
            all.insert(name, need);
        }
    }
    Ok(all)
}

/// The manifest and the source of the crate that has the others in one library.
pub(super) fn wrapper(folder: &Path, needs: &BTreeMap<String, Need>) -> [(&'static str, String); 2] {
    let path = |path: &Path| quoted(&path.to_string_lossy());
    // The builds of all the projects of the user are in one folder.
    let mut manifest = format!(
        "[package]\nname = \"rt-crates-{}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[lib]\npath = \"lib.rs\"\n\
         crate-type = [\"staticlib\"]\n\n[dependencies]\n",
        digits(folder)
    );
    let mut source = String::new();
    for (name, need) in needs {
        // Writing to a string cannot fail.
        let _ = match need {
            Need::Path(at) => writeln!(manifest, "{} = {{ path = {} }}", quoted(name), path(at)),
            Need::Version(version) => writeln!(manifest, "{} = {}", quoted(name), quoted(version)),
        };
        let _ = writeln!(source, "extern crate {} as _;", name.replace('-', "_"));
    }
    let author = path(&toolchain().join(LIBRARY));
    let _ = write!(
        manifest,
        "\n[patch.crates-io]\nrt = {{ path = {author} }}\n\n[profile.release]\npanic = \"unwind\"\n\n[workspace]\n"
    );
    [("Cargo.toml", manifest), ("lib.rs", source)]
}
