//! The Rust crates of a project (060): one build of all of them with the Rust toolchain of the machine, the modules that
//! the program imports as `crate:<name>`, and the archive that the linker takes.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::{fs, io};

use rt_names::Target;
use rt_pkg::store::user_cache;
use rt_project::project::{Project, ProjectError, toolchain};
use rtc_diag::{Code, Diagnostic, Report, Severity, Source, Span};
use rtc_ffi::records::{Exports, Runs, VERSION, Wrong, file_name, read};
use rtc_ffi::{module, statics};
use rtc_link::inputs::{Libc, Program};
use rtc_link::sbom;

use cargo::{Built, Cargo, Task};
use needs::{NATIVE, Need, libraries, needs, shared, wrapper};

mod cargo;
mod lock;
mod needs;
pub mod unsafety;
pub mod versions;

/// How the commands of cargo may change what is on the machine.
#[derive(Clone, Copy, Debug, Default)]
pub struct Network {
    /// Nothing is downloaded.
    pub is_offline: bool,
    /// `rt.lock` does not change.
    pub is_locked: bool,
}

/// What an executable takes of the crates.
#[derive(Clone, Debug, Default)]
pub struct Native {
    /// The archive with all of them; none without any.
    pub archive: Option<PathBuf>,
    /// Those of the registry of Rust, for the bill of materials.
    pub crates: Vec<sbom::Crate>,
    /// The C libraries that they need.
    libraries: Vec<String>,
    /// Where those may be.
    search: Vec<PathBuf>,
}

impl Native {
    /// What the link of a program has of them.
    #[must_use]
    pub fn program(&self) -> Program {
        Program {
            ffi: self.archive.iter().cloned().collect(),
            ffi_libraries: self.libraries.clone(),
            ffi_search: self.search.clone(),
            ..Program::default()
        }
    }
}

/// The folder of the crate that builds the others, from that of `rt.lock`.
const WRAPPER: &str = ".rt/crates";
/// The folders of the modules of the crates and of the C libraries, from that of the project.
const MODULES: [&str; 2] = [".rt/types/crate", ".rt/types/c"];
/// The folder of the crates that an author uses, from that of the toolchain.
const LIBRARY: &str = "crates/rt-native";

fn unwritten(path: &Path, error: &io::Error) -> ProjectError {
    ProjectError::Missing(format!("cannot write `{}`: {error}", path.display()))
}

/// An error of the project that has no place in a file.
fn wrong(found: Diagnostic) -> ProjectError {
    ProjectError::Wrong(Report::new(vec![found]), Vec::new())
}

/// The start of the hash of a folder, which tells it from others.
fn digits(folder: &Path) -> String {
    let hash = rt_blake3::hash(folder.to_string_lossy().as_bytes());
    let start = hash.iter().take(8).fold(0_u64, |all, byte| all << 8 | u64::from(*byte));
    format!("{start:016x}")
}

/// Writes a file whose text is another one.
fn write(path: &Path, text: &str) -> Result<(), ProjectError> {
    if fs::read(path).is_ok_and(|given| given == text.as_bytes()) {
        return Ok(());
    }
    let folder = path.parent().map_or(Ok(()), fs::create_dir_all);
    folder.and_then(|()| fs::write(path, text)).map_err(|error| unwritten(path, &error))
}

/// The crates of a project, ready for cargo; none when it has no crate.
fn prepared(project: &Project, network: Network) -> Result<Option<Cargo>, ProjectError> {
    let needs = shared(project)?;
    if needs.is_empty() {
        return Ok(None);
    }
    let root = project.root();
    let folder = root.join(WRAPPER);
    for (name, text) in wrapper(&folder, &needs) {
        write(&folder.join(name), &text)?;
    }
    lock::restore(&root, &folder)?;
    let target = user_cache().unwrap_or_else(|| root.join(".rt/cache")).join("crates");
    let cargo = Cargo::read(folder, target, network)?;
    let author = toolchain().join(LIBRARY).join("Cargo.toml");
    let is_other = |package: &&cargo::Package| {
        package.name == "rt" && fs::canonicalize(&package.manifest).ok() != fs::canonicalize(&author).ok()
    };
    if let Some(other) = cargo.packages.iter().find(is_other) {
        let message = format!("a crate needs the version {} of the crate `rt`", other.version);
        return Err(mismatch(message));
    }
    lock::keep(&root, lock::locked(&cargo.folder), network.is_locked)?;
    Ok(Some(cargo))
}

fn mismatch(message: String) -> ProjectError {
    wrong(Code::FfiAbiMismatch.diagnostic(message))
}

/// The records that `rt::export` wrote when a crate was compiled; those of nothing when it does not use the attribute.
fn records(cargo: &Cargo, name: &str) -> Result<String, ProjectError> {
    let none = || Ok(format!("(records {VERSION})\n"));
    let Some(package) = cargo.direct(name) else { return none() };
    let folder = package.manifest.parent().unwrap_or(&package.manifest).to_string_lossy();
    let path = cargo.records().join(file_name(&name.replace('-', "_"), &folder));
    match fs::read_to_string(&path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => none(),
        read => read.map_err(|error| ProjectError::Missing(format!("cannot read `{}`: {error}", path.display()))),
    }
}

/// What a crate exports.
fn exports(name: &str, records: &str) -> Result<Exports, ProjectError> {
    read(records).map_err(|error| match error {
        Wrong::Version(given) => mismatch(format!("the crate `{name}` has records of the version {given}")),
        Wrong::Line(line) => mismatch(format!("the record {line} of the crate `{name}` cannot be read")),
        Wrong::Type(item, ty) => {
            let message = format!("`{item}` of the crate `{name}` uses `{ty}`, which the crate does not export");
            wrong(Code::FfiUnsupportedType.diagnostic(message).help(format!("Put `#[rt::export]` on `{ty}`.")))
        }
    })
}

/// Compiles the crates of a project as far as their types, and writes the modules that the program imports.
///
/// # Errors
///
/// A crate that does not compile, or whose exports have no type in a program.
pub fn declare(project: &Project, network: Network) -> Result<(), ProjectError> {
    let (own, of_c) = (needs(project)?, libraries(project)?);
    let folders = MODULES.map(|folder| project.folder.join(folder));
    let [modules, modules_of_c] = &folders;
    let mut wanted = Vec::new();
    if !own.is_empty() || !of_c.is_empty() {
        let Some(cargo) = prepared(project, network)? else { return Ok(()) };
        cargo.run(Task::Check)?;
        for name in own.keys() {
            let records = records(&cargo, name)?;
            let files = module::files(name, &exports(name, &records)?);
            wanted.push((cargo.folder.join(format!("{name}.records")), records));
            wanted.extend(placed(modules, name, files));
        }
        for (name, library) in &of_c {
            let files = module::files_of_c(&library.name, name, &exports(name, &records(&cargo, name)?)?);
            wanted.extend(placed(modules_of_c, &library.name, files));
        }
    } else {
        versions::release(project, network)?;
    }
    let kept: BTreeSet<&PathBuf> = wanted.iter().map(|(path, _)| path).collect();
    folders.iter().try_for_each(|folder| clean(folder, &kept))?;
    wanted.iter().try_for_each(|(path, text)| write(path, text))
}

/// Whether a project needs the Rust of the machine; one whose declarations are wrong will.
#[must_use]
pub fn uses_rust(project: &Project) -> bool {
    needs(project).map_or(true, |all| !all.is_empty()) || libraries(project).map_or(true, |all| !all.is_empty())
}

/// The files of a module with their paths.
fn placed(folder: &Path, name: &str, files: module::Files) -> [(PathBuf, String); 2] {
    [(folder.join(format!("{name}.ts")), files.module), (folder.join(name).join("native.ts"), files.native)]
}

/// Removes the modules of the crates that the project no longer names, which are not `kept`.
fn clean(folder: &Path, kept: &BTreeSet<&PathBuf>) -> Result<(), ProjectError> {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            clean(&path, kept)?;
        } else if !kept.contains(&path) {
            fs::remove_file(&path).map_err(|error| unwritten(&path, &error))?;
        }
    }
    Ok(())
}

/// Builds the archive of the crates for a target.
///
/// # Errors
///
/// A crate that does not compile for the target.
pub fn native(project: &Project, network: Network, target: Target, libc: Libc) -> Result<Native, ProjectError> {
    if needs(project)?.is_empty() && libraries(project)?.is_empty() {
        return Ok(Native::default());
    }
    let Some(cargo) = prepared(project, network)? else { return Ok(Native::default()) };
    let triple = if libc == Libc::Musl { target.musl_triple } else { target.gnu_triple };
    let Built { archive, libraries, search } = cargo.run(Task::Build(triple))?;
    let crates = lock::listed(&cargo);
    // The archives that the project brings go first: those of the target, and those that are of any.
    let own = project.folder.join(NATIVE);
    let search = [own.join(target.name), own].into_iter().chain(search).collect();
    Ok(Native { archive, crates, libraries, search })
}

/// The Rust files of a folder and of the folders in it.
fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    let mut found: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|one| one.path()).collect();
    found.sort();
    for path in found {
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            out.push(path);
        }
    }
}

/// The state that the cores would share, in the crates of this machine that export a function which runs on a core
/// (060 FR-008).
///
/// # Errors
///
/// When the manifest of the project is wrong.
pub fn warnings(project: &Project) -> Result<(Vec<Diagnostic>, Vec<Source>), ProjectError> {
    let (mut found, mut files) = (Vec::new(), Vec::new());
    // A member of a workspace has its C libraries read here, and refused when it does not allow them.
    libraries(project)?;
    for (name, need) in needs(project)? {
        let Need::Path(folder) = need else { continue };
        let mut paths = Vec::new();
        sources(&folder.join("src"), &mut paths);
        let texts: Vec<(PathBuf, String)> =
            paths.into_iter().filter_map(|path| fs::read_to_string(&path).ok().map(|text| (path, text))).collect();
        if !runs_on_core(project, &name) {
            continue;
        }
        for (path, text) in texts {
            let shared = statics::shared(&text);
            if shared.is_empty() {
                continue;
            }
            let file = files.len();
            found.extend(shared.iter().map(|one| warning(one, file, &text)));
            let shown = path.canonicalize().unwrap_or(path);
            let shown = shown.strip_prefix(&project.folder).unwrap_or(&shown).to_string_lossy().into_owned();
            files.push(Source::project(shown, text));
        }
    }
    Ok((found, files))
}

fn warning(one: &statics::Shared, file: usize, text: &str) -> Diagnostic {
    let message = match one.what {
        "static mut" => format!("every core of the program shares the `static mut` `{}`", one.name),
        lock => format!("a core that waits for the `{lock}` of `{}` stops all its requests", one.name),
    };
    let start = text.split_inclusive('\n').take(one.line - 1).map(str::len).sum::<usize>();
    let line = text[start..].lines().next().unwrap_or_default();
    let indent = line.len() - line.trim_start().len();
    let offset = |at: usize| u32::try_from(at).unwrap_or(u32::MAX);
    let span = Span { file, start: offset(start + indent), end: offset(start + line.trim_end().len()) };
    Code::FfiStaticMut.diagnostic(message).severity(Severity::Warning).at(span, "")
}

/// Whether a crate, from the records that [`declare`] kept, has a function that a core calls.
fn runs_on_core(project: &Project, name: &str) -> bool {
    let records = project.root().join(WRAPPER).join(format!("{name}.records"));
    let exports = fs::read_to_string(records).ok().and_then(|text| read(&text).ok()).unwrap_or_default();
    exports.functions.iter().any(|function| function.runs != Runs::OnPool)
}
