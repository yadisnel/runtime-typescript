//! The runs of cargo that compile the crates of a project, and what they say.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::SystemTime;

use rt_json_core::Value;
use rt_pkg::resolve::Update;
use rt_project::project::ProjectError;
use rtc_diag::{Code, Diagnostic, Report, Source, Span};
use rtc_ffi::records::file_name;

use super::{Network, wrong};

/// The variable with the folder where `rt::export` writes its records.
const RECORDS: &str = "RT_EXPORT_DIR";

/// A crate of the build.
#[derive(Clone, Debug)]
pub(super) struct Package {
    pub name: String,
    pub version: String,
    /// Its `Cargo.toml`.
    pub manifest: PathBuf,
    /// Whether it is of the registry of Rust.
    pub is_public: bool,
    /// Whether the project names it. The graph may have other versions of it, which the crates need.
    is_direct: bool,
    pub license: String,
}

/// The build of the crates of a project.
#[derive(Debug)]
pub(super) struct Cargo {
    /// The folder of the crate that has the others.
    pub folder: PathBuf,
    /// Every crate that takes part.
    pub packages: Vec<Package>,
    /// The folder of what cargo compiles, for all the projects of the user.
    target: PathBuf,
}

/// What cargo does.
#[derive(Clone, Copy, Debug)]
pub(super) enum Task {
    /// Only the types, for this machine.
    Check,
    /// The library, for a target of Rust.
    Build(&'static str),
}

/// What cargo made.
#[derive(Debug, Default)]
pub(super) struct Built {
    /// The library, after [`Task::Build`].
    pub archive: Option<PathBuf>,
    /// The C libraries that it needs, without those of every program.
    pub libraries: Vec<String>,
    /// The folders where the build scripts of the crates say that they are.
    pub search: Vec<PathBuf>,
}

/// What the Rust compiler says before the C libraries that a static one needs.
const NEEDED: &str = "native-static-libs: ";
/// Those that the linker of rt gives to every program.
const USUAL: [&str; 11] = ["c", "dl", "gcc", "gcc_eh", "gcc_s", "m", "pthread", "resolv", "rt", "unwind", "util"];

fn run(command: &mut Command) -> Result<Output, ProjectError> {
    command.output().map_err(|error| {
        let help = "Install Rust from https://rustup.rs. `rt doctor` says what else the crates need.";
        wrong(
            Code::FfiBuild
                .diagnostic(format!("the project has Rust crates and `cargo` does not run: {error}"))
                .help(help),
        )
    })
}

/// The error of a run that says nothing of the code.
fn failed(output: &Output) -> ProjectError {
    let text = String::from_utf8_lossy(&output.stderr);
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let first = lines.find_map(|line| line.strip_prefix("error: ")).unwrap_or("cargo failed").to_owned();
    if first.contains("the requirement `rt = ") {
        return super::mismatch(format!("a crate does not take the `rt` of this toolchain: {first}"));
    }
    let found = Code::FfiBuild.diagnostic(format!("the crates of the project cannot be built: {first}"));
    wrong(lines.filter(|line| *line != "Caused by:").fold(found, Diagnostic::note))
}

impl Cargo {
    /// The crates of the build in `folder`, which downloads those that the machine does not have.
    pub fn read(folder: PathBuf, target: PathBuf, network: Network) -> Result<Self, ProjectError> {
        let ask = |options: &[&str]| {
            let mut command = Command::new("cargo");
            command.args(["metadata", "--format-version", "1", "--manifest-path"]).arg(folder.join("Cargo.toml"));
            run(command.args(options))
        };
        // Without the network first: a build with everything on the machine asks nobody.
        let mut output = ask(&["--offline"])?;
        if !output.status.success() && !network.is_offline {
            output = ask(&[])?;
        }
        if !output.status.success() {
            return Err(failed(&output));
        }
        let all = rt_json_core::parse(&output.stdout).ok();
        let direct = all.as_ref().and_then(direct).unwrap_or_default();
        let all = all.as_ref().and_then(|all| all.get("packages")).and_then(Value::as_array).unwrap_or_default();
        Ok(Self { folder, target, packages: all.iter().filter_map(|one| package(one, &direct)).collect() })
    }

    /// Moves the crates that `update` names to their highest versions that fit.
    pub fn update(&self, update: &Update, network: Network) -> Result<(), ProjectError> {
        let mut command = Command::new("cargo");
        command.args(["update", "--manifest-path"]).arg(self.folder.join("Cargo.toml"));
        match update {
            Update::Nothing => return Ok(()),
            Update::All => {}
            Update::Only(names) => _ = command.args(names),
            Update::Precise(name, version) => _ = command.arg(name).arg("--precise").arg(version.to_string()),
        }
        if network.is_offline {
            command.arg("--offline");
        }
        let output = run(&mut command)?;
        if output.status.success() { Ok(()) } else { Err(failed(&output)) }
    }

    /// The crate that the project names.
    pub fn direct(&self, name: &str) -> Option<&Package> {
        self.packages.iter().find(|package| package.is_direct && package.name == name)
    }

    /// The folder of the records.
    pub fn records(&self) -> PathBuf {
        self.target.join("records")
    }

    /// The file with the records of a crate and when it was written.
    fn written(&self) -> BTreeMap<PathBuf, Option<SystemTime>> {
        let file = |package: &Package| {
            let folder = package.manifest.parent().unwrap_or(&package.manifest).to_string_lossy();
            let path = self.records().join(file_name(&package.name.replace('-', "_"), &folder));
            let time = fs::metadata(&path).and_then(|about| about.modified()).ok();
            (path, time)
        };
        self.packages.iter().map(file).collect()
    }

    /// Compiles the crates.
    pub fn run(&self, task: Task) -> Result<Built, ProjectError> {
        let records = self.records();
        fs::create_dir_all(&records).map_err(|error| super::unwritten(&records, &error))?;
        let before = self.written();
        let mut command = Command::new("cargo");
        match task {
            Task::Check => command.arg("check"),
            Task::Build(triple) => command.args(["rustc", "--target", triple]),
        };
        // What is missing was downloaded to read the crates.
        command.args(["--release", "--lib", "--offline", "--message-format", "json", "--manifest-path"]);
        command.arg(self.folder.join("Cargo.toml")).arg("--target-dir").arg(&self.target).env(RECORDS, &records);
        if matches!(task, Task::Build(_)) {
            command.args(["--", "--print", "native-static-libs"]);
        }
        let output = run(&mut command)?;
        let text = String::from_utf8_lossy(&output.stdout);
        let messages: Vec<Value> = text.lines().filter_map(|line| rt_json_core::parse(line.as_bytes()).ok()).collect();
        if !output.status.success() {
            return Err(told(&messages).unwrap_or_else(|| failed(&output)));
        }
        self.forget(&messages, &before)?;
        Ok(Built {
            archive: archive(&messages, &self.folder.join("Cargo.toml")),
            libraries: libraries(&messages),
            search: search(&messages),
        })
    }

    /// Removes the records of the crates that were compiled again and no longer export anything.
    fn forget(&self, messages: &[Value], before: &BTreeMap<PathBuf, Option<SystemTime>>) -> Result<(), ProjectError> {
        let compiled = messages.iter().filter(|message| {
            text(message, "reason") == "compiler-artifact"
                && message.get("fresh").and_then(Value::as_bool) == Some(false)
        });
        let compiled: Vec<&str> = compiled.map(|message| text(message, "manifest_path")).collect();
        let now = self.written();
        for package in self.packages.iter().filter(|package| compiled.contains(&&*package.manifest.to_string_lossy())) {
            let folder = package.manifest.parent().unwrap_or(&package.manifest).to_string_lossy();
            let path = self.records().join(file_name(&package.name.replace('-', "_"), &folder));
            let is_old = now.get(&path).is_some_and(|time| time.is_some() && before.get(&path) == Some(time));
            if is_old {
                fs::remove_file(&path).map_err(|error| super::unwritten(&path, &error))?;
            }
        }
        Ok(())
    }
}

fn text<'v>(value: &'v Value, key: &str) -> &'v str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// The ids of the crates that the one of the build needs by itself.
fn direct(metadata: &Value) -> Option<Vec<&str>> {
    let resolve = metadata.get("resolve")?;
    let root = text(resolve, "root");
    let own = resolve.get("nodes")?.as_array()?.iter().find(|node| text(node, "id") == root)?;
    Some(own.get("dependencies")?.as_array()?.iter().filter_map(Value::as_str).collect())
}

fn package(value: &Value, direct: &[&str]) -> Option<Package> {
    let source = value.get("source").and_then(Value::as_str);
    Some(Package {
        name: value.get("name")?.as_str()?.to_owned(),
        version: value.get("version")?.as_str()?.to_owned(),
        manifest: value.get("manifest_path")?.as_str()?.into(),
        is_public: source.is_some_and(|source| source.starts_with("registry+")),
        is_direct: direct.contains(&text(value, "id")),
        license: text(value, "license").to_owned(),
    })
}

/// The library that cargo made of a crate.
fn archive(messages: &[Value], manifest: &Path) -> Option<PathBuf> {
    let own = messages.iter().find(|message| {
        text(message, "reason") == "compiler-artifact" && Path::new(text(message, "manifest_path")) == manifest
    })?;
    let files = own.get("filenames")?.as_array()?.iter().filter_map(Value::as_str).map(PathBuf::from);
    files.into_iter().find(|path| path.extension().is_some_and(|extension| extension == "a"))
}

/// The C libraries that the library needs, `z` for `-lz`.
fn libraries(messages: &[Value]) -> Vec<String> {
    let notes = messages.iter().filter_map(|message| message.get("message")).map(|message| text(message, "message"));
    let mut out: Vec<String> = Vec::new();
    for name in notes.filter_map(|note| note.strip_prefix(NEEDED)).flat_map(str::split_whitespace) {
        let Some(name) = name.strip_prefix("-l") else { continue };
        if !USUAL.contains(&name) && !out.iter().any(|one| one == name) {
            out.push(name.to_owned());
        }
    }
    out
}

/// The folders of `cargo:rustc-link-search`.
fn search(messages: &[Value]) -> Vec<PathBuf> {
    let scripts = messages.iter().filter(|message| text(message, "reason") == "build-script-executed");
    let paths = scripts.filter_map(|message| message.get("linked_paths")).filter_map(Value::as_array).flatten();
    // `native=/usr/lib`, with the kind of what is there or without it.
    let path = |given: &str| PathBuf::from(given.split_once('=').map_or(given, |(_, path)| path));
    paths.filter_map(Value::as_str).map(path).collect()
}

/// The errors of the compiler of Rust at their places; none when it did not say any.
fn told(messages: &[Value]) -> Option<ProjectError> {
    let (mut found, mut sources) = (Vec::new(), Vec::new());
    let errors = messages.iter().filter(|message| text(message, "reason") == "compiler-message");
    for message in errors.filter_map(|message| message.get("message")).filter(|one| text(one, "level") == "error") {
        let spans = message.get("spans").and_then(Value::as_array).unwrap_or_default();
        let primary = spans.iter().find(|span| span.get("is_primary").and_then(Value::as_bool) == Some(true));
        // The last message, "aborting due to", is at no place.
        if let Some(span) = primary {
            found.push(diagnostic(message, span, &mut sources));
        }
    }
    (!found.is_empty()).then(|| ProjectError::Wrong(Report::new(found), sources))
}

/// An error of the compiler of Rust, or of `rt::export`, whose messages begin with the code of rt.
fn diagnostic(message: &Value, span: &Value, sources: &mut Vec<Source>) -> Diagnostic {
    let said = text(message, "message");
    let unsupported = Code::FfiUnsupportedType;
    let found = match said.strip_prefix(unsupported.name()).and_then(|rest| rest.strip_prefix(": ")) {
        Some(said) => unsupported.diagnostic(said),
        None => Code::FfiBuild.diagnostic(said),
    };
    let children = message.get("children").and_then(Value::as_array).unwrap_or_default();
    let found = children.iter().map(|child| text(child, "message")).fold(found, Diagnostic::note);
    let path = text(span, "file_name");
    let file = sources.iter().position(|source| source.path == path).unwrap_or_else(|| {
        sources.push(Source::project(path, fs::read_to_string(path).unwrap_or_default()));
        sources.len() - 1
    });
    let offset = |key: &str| {
        let offset = span.get(key).and_then(Value::as_u64).and_then(|offset| u32::try_from(offset).ok());
        offset.unwrap_or_default().min(u32::try_from(sources[file].text.len()).unwrap_or(u32::MAX))
    };
    found.at(Span { file, start: offset("byte_start"), end: offset("byte_end") }, text(span, "label"))
}
