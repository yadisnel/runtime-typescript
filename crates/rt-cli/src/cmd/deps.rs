//! `rt add`, `rt remove`, `rt update`, `rt outdated`, `rt audit` and `rt vendor` (`contracts/api-dependencies.md`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Component, Path, PathBuf};

use rt_json_core::{Object, Value as Json, to_string};
use rt_names::MANIFEST_FILE;
use rt_names::{DEFAULT_REGISTRY, PRODUCT};
use rt_pkg::edit;
use rt_pkg::lock::{Lock, quoted};
use rt_pkg::manifest::POLICY;
use rt_pkg::name::{CRATE_NAME_RULE, NAME_RULE, is_crate_name, is_name};
use rt_pkg::prepare::Session;
use rt_pkg::range::Requirement;
use rt_pkg::registry::{Advisory, Severity};
use rt_pkg::resolve::{Update, highest, usable};
use rt_pkg::verify::Provenance;
use rt_pkg::version::Version;
use rt_pkg::wanted::{Origin, Reference, Wanted};
use rt_pkg::workspace::relative;
use rt_project::project::{Project, ProjectError};
use rt_toml::tree::{self, Value};

use crate::args::{Invocation, UsageError};
use crate::cmd::check::{in_folder, without_project};
use crate::cmd::project;
use crate::cmd::session::{lines, network, open};
use crate::commands::{Output, exit};
use crate::crates::{unsafety, versions};

/// The tables with the packages that a project needs.
const NEEDS: &str = "dependencies";
const DEV_NEEDS: &str = "dev-dependencies";
/// The table with the crates of the project.
const CRATES: &str = "crates";
/// The folder of `rt vendor` when nobody names one.
const VENDOR: &str = "vendor";
/// What the source of a package of a registry starts with, in `rt.lock`.
const REGISTRY: &str = "registry+";

/// Why a command did nothing.
enum Refusal {
    /// The arguments are not understood.
    Usage(String),
    /// The project, a registry or a repository.
    Project(ProjectError),
}

impl From<ProjectError> for Refusal {
    fn from(error: ProjectError) -> Self {
        Self::Project(error)
    }
}

type Done = Result<Output, Refusal>;

fn shown(invocation: &Invocation, done: Done) -> Output {
    match done {
        Ok(output) => output,
        Err(Refusal::Project(error)) => without_project(invocation, error),
        Err(Refusal::Usage(message)) => Output::usage(&UsageError { message, command: Some(invocation.command.name) }),
    }
}

fn usage<T>(message: impl Into<String>) -> Result<T, Refusal> {
    Err(Refusal::Usage(message.into()))
}

/// Text for the person, unless it asked for silence.
fn note(invocation: &Invocation, text: String) -> Output {
    if invocation.has("--quiet") { Output::default() } else { Output::note(text) }
}

/// Changes `rt.toml` and makes the lock right; a manifest whose packages cannot be resolved is left as it was.
fn changed(invocation: &Invocation, project: &Project, new: &str) -> Result<String, ProjectError> {
    let path = project.folder.join(MANIFEST_FILE);
    let wrong = |error| ProjectError::Missing(format!("cannot write `{}`: {error}", path.display()));
    let old = fs::read(&path).map_err(wrong)?;
    fs::write(&path, new).map_err(wrong)?;
    // The whole manifest is read again: the schema has more rules than the packages.
    let made = Project::find(&project.folder, Some(MANIFEST_FILE)).and_then(|new| {
        let (_, mut changes) = open(invocation, &new)?.ready()?;
        if versions::are_other(project, &new)? {
            changes.extend(versions::settle(&new, network(invocation), &Update::Nothing)?);
        }
        Ok(lines(&changes))
    });
    if made.is_err() {
        fs::write(&path, old).map_err(wrong)?;
    }
    made
}

fn text_of(project: &Project) -> Result<String, ProjectError> {
    let path = project.folder.join(MANIFEST_FILE);
    fs::read_to_string(&path)
        .map_err(|error| ProjectError::Missing(format!("cannot read `{}`: {error}", path.display())))
}

/// `rt add`.
pub fn add(invocation: &Invocation) -> Output {
    shown(invocation, added(invocation))
}

/// The name and the requirement of `name@^2.1`, of a package or of a crate of Rust.
fn spec(given: &str, is_crate: bool) -> Result<(String, Option<Requirement>), Refusal> {
    let at = given.char_indices().skip(1).find(|(_, c)| *c == '@').map(|(at, _)| at);
    let (name, asked) = at.map_or((given, None), |at| (&given[..at], Some(&given[at + 1..])));
    if is_crate && !is_crate_name(name) {
        return usage(format!("`{name}` cannot name a crate; {CRATE_NAME_RULE}"));
    }
    if !is_crate && !is_name(name) {
        return usage(format!("`{name}` cannot name a package; {NAME_RULE}"));
    }
    let requirement = asked.map(|text| {
        let wrong = || Refusal::Usage(format!("`{text}` is no requirement; one is like `^2.1` or `1.4.0`"));
        Requirement::parse(text).ok_or_else(wrong)
    });
    Ok((name.to_owned(), requirement.transpose()?))
}

/// The folder `path`, which the person wrote, as a place of a package of the project.
fn from_folder(invocation: &Invocation, project: &Project, path: &str) -> Result<Origin, ProjectError> {
    let missing = |why: String| ProjectError::Missing(format!("cannot open the folder `{path}`: {why}"));
    let folder = in_folder(invocation, path).canonicalize().map_err(|error| missing(error.to_string()))?;
    relative(&project.folder, &folder).map(Origin::Path).ok_or_else(|| missing("its path is not UTF-8".to_owned()))
}

/// Where the packages come from, when the command says it.
fn place(invocation: &Invocation, project: &Project) -> Result<Option<Origin>, Refusal> {
    let references = ["--tag", "--rev", "--branch"].map(|name| invocation.value(name).map(str::to_owned));
    let reference = match references {
        [None, None, None] => Reference::Head,
        [Some(tag), None, None] => Reference::Tag(tag),
        [None, Some(revision), None] => Reference::Revision(revision),
        [None, None, Some(branch)] => Reference::Branch(branch),
        _ => return usage("`--tag`, `--rev` and `--branch` do not go together"),
    };
    let origins = ["--path", "--git", "--registry", "--crate"].iter().filter(|name| invocation.has(name)).count();
    if origins > 1 {
        return usage("a package comes from one place: `--path`, `--git`, `--registry` or `--crate`");
    }
    if reference != Reference::Head && !invocation.has("--git") {
        return usage("`--tag`, `--rev` and `--branch` go with `--git`");
    }
    if let Some(path) = invocation.value("--path") {
        return Ok(Some(from_folder(invocation, project, path)?));
    }
    if let Some(address) = invocation.value("--git") {
        return Ok(Some(Origin::Git(address.to_owned(), reference)));
    }
    if invocation.has("--crate") {
        return Ok(Some(Origin::Crate));
    }
    Ok(invocation.value("--registry").map(|name| Origin::Registry(Some(name.to_owned()))))
}

/// The name that a crate of Rust gives itself.
fn name_of_crate(folder: &Path) -> Result<String, ProjectError> {
    let path = folder.join("Cargo.toml");
    let missing = |why: String| ProjectError::Missing(format!("cannot read `{}`: {why}", path.display()));
    let text = fs::read_to_string(&path).map_err(|error| missing(error.to_string()))?;
    let root = tree::parse(&text).ok();
    match root.as_ref().and_then(|root| root.get("package")).map(|item| &item.value) {
        Some(Value::Table(package)) => match package.get("name").map(|item| &item.value) {
            Some(Value::String(name)) => Ok(name.clone()),
            _ => Err(missing("it has no `package.name`".to_owned())),
        },
        _ => Err(missing("it has no `[package]`".to_owned())),
    }
}

/// Adds a crate that is in a folder of this machine, which has a table of its own.
fn added_crate(invocation: &Invocation, project: &Project, path: &str) -> Done {
    if invocation.has("--dev") {
        return usage("a crate with `--path` is not only for the tests: it goes without `--dev`");
    }
    let asked = invocation.arguments.iter().map(|given| spec(given, true)).collect::<Result<Vec<_>, _>>()?;
    let name = match asked.as_slice() {
        [] => name_of_crate(&in_folder(invocation, path))?,
        [(name, None)] => name.clone(),
        [_] => return usage("a crate with `--path` has the version of its folder"),
        _ => return usage("`--path` and `--git` have one package"),
    };
    let wanted = Wanted { origin: from_folder(invocation, project, path)?, requirement: Requirement::any() };
    let text = edit::set(&text_of(project)?, &[CRATES], &name, &wanted.to_string()).map_err(ProjectError::Missing)?;
    let said = format!("[{CRATES}] {} = {wanted}\n", edit::key(&name));
    Ok(note(invocation, said + &changed(invocation, project, &text)?))
}

/// What `rt.toml` gets for a package that the command names.
fn wanted(
    session: &mut Session,
    origin: Option<&Origin>,
    name: &str,
    asked: Option<Requirement>,
) -> Result<Wanted, Refusal> {
    let workspace = session.place.workspace.as_ref();
    let is_shared = workspace.is_some_and(|all| all.member(name).is_some() || all.shared(name).is_some());
    if origin.is_none() && asked.is_none() && is_shared {
        return Ok(Wanted { origin: Origin::Workspace, requirement: Requirement::any() });
    }
    let origin = origin.cloned().unwrap_or(Origin::Registry(None));
    let requirement = match (&origin, asked) {
        (_, Some(asked)) => asked,
        (Origin::Registry(registry), None) => {
            let unknown =
                || Refusal::Usage(format!("`[registries]` has no `{}`", registry.as_deref().unwrap_or_default()));
            let address = session.place.registries().registry(registry.as_deref()).ok_or_else(unknown)?.to_owned();
            Requirement::compatible(&highest(&mut session.registries, &address, name)?)
        }
        (Origin::Crate, None) => return usage(format!("`--crate` needs the version of `{name}`, as in `{name}@0.5`")),
        _ => Requirement::any(),
    };
    Ok(Wanted { origin, requirement })
}

fn added(invocation: &Invocation) -> Done {
    let project = project(invocation)?;
    let is_alone = ["--git", "--registry"].iter().all(|name| !invocation.has(name));
    if let Some(path) = invocation.value("--path").filter(|_| invocation.has("--crate") && is_alone) {
        return added_crate(invocation, &project, path);
    }
    let origin = place(invocation, &project)?;
    let mut session = open(invocation, &project)?;
    let is_crate = invocation.has("--crate");
    let mut asked = invocation.arguments.iter().map(|given| spec(given, is_crate)).collect::<Result<Vec<_>, _>>()?;
    if let Some(origin @ (Origin::Path(_) | Origin::Git(..))) = &origin {
        if asked.len() > 1 {
            return usage("`--path` and `--git` have one package");
        }
        if asked.is_empty() {
            let wanted = Wanted { origin: origin.clone(), requirement: Requirement::any() };
            asked.push((session.name_at(&wanted, &project.folder)?, None));
        }
    }
    if asked.is_empty() {
        return usage("`rt add` needs the name of a package");
    }
    let (table, other) = if invocation.has("--dev") { (DEV_NEEDS, NEEDS) } else { (NEEDS, DEV_NEEDS) };
    let (mut text, mut said) = (text_of(&project)?, String::new());
    for (name, requirement) in asked {
        let wanted = wanted(&mut session, origin.as_ref(), &name, requirement)?;
        // A package is in one of the two tables.
        let new =
            edit::unset(&text, &[other], &name).and_then(|text| edit::set(&text, &[table], &name, &wanted.to_string()));
        text = new.map_err(ProjectError::Missing)?;
        // Writing to a string cannot fail.
        let _ = writeln!(said, "[{table}] {} = {wanted}", edit::key(&name));
    }
    said.push_str(&changed(invocation, &project, &text)?);
    Ok(note(invocation, said))
}

/// `rt remove`.
pub fn remove(invocation: &Invocation) -> Output {
    shown(invocation, removed(invocation))
}

fn removed(invocation: &Invocation) -> Done {
    let project = project(invocation)?;
    if invocation.arguments.is_empty() {
        return usage("`rt remove` needs the name of a package");
    }
    let packages = &project.manifest.packages;
    let is_crate = |name: &String| match project.manifest.get(CRATES) {
        Some(Value::Table(table)) => table.get(name).is_some(),
        _ => false,
    };
    let is_package = |name: &String| packages.needs.iter().chain(&packages.dev_needs).any(|(need, _)| need == name);
    let has = |name: &String| is_package(name) || is_crate(name);
    if let Some(name) = invocation.arguments.iter().find(|name| !has(name)) {
        return usage(format!("`rt.toml` has no dependency `{name}`"));
    }
    let mut text = text_of(&project)?;
    for name in &invocation.arguments {
        for table in [NEEDS, DEV_NEEDS, CRATES] {
            text = edit::unset(&text, &[table], name).map_err(ProjectError::Missing)?;
        }
    }
    let said = changed(invocation, &project, &text)?;
    Ok(note(invocation, said))
}

/// `rt update`.
pub fn update(invocation: &Invocation) -> Output {
    shown(invocation, updated(invocation))
}

fn updated(invocation: &Invocation) -> Done {
    let project = project(invocation)?;
    let mut session = open(invocation, &project)?;
    let lock = session.lock()?;
    let names = &invocation.arguments;
    let of_rust = lock.crates.iter().any(|one| names.is_empty() || names.contains(&one.name));
    let is_package = |name: &String| lock.packages.iter().any(|package| package.name == *name);
    let is_locked = |name: &String| is_package(name) || lock.crates.iter().any(|one| one.name == *name);
    if let Some(name) = names.iter().find(|name| !is_locked(name)) {
        return usage(format!("`rt.lock` has no package `{name}`"));
    }
    let update = match (invocation.value("--precise"), names.as_slice()) {
        (Some(text), [name]) => match Version::parse(text) {
            Some(version) => Update::Precise(name.clone(), version),
            None => return usage(format!("`{text}` is no version; one has three numbers, as in `1.0.0`")),
        },
        (Some(_), _) => return usage("`--precise` takes one package"),
        (None, []) => Update::All,
        (None, names) => Update::Only(names.iter().cloned().collect()),
    };
    let mut changes = Vec::new();
    if names.is_empty() || names.iter().any(is_package) {
        changes = session.update(&update)?.1;
    }
    if of_rust {
        // Cargo refuses the names that are of packages.
        let update = match update {
            Update::Only(names) => Update::Only(names.into_iter().filter(|name| !is_package(name)).collect()),
            update => update,
        };
        changes.extend(versions::settle(&project, network(invocation), &update)?);
    }
    if changes.is_empty() {
        return Ok(note(invocation, "every package is at the highest version that fits\n".to_owned()));
    }
    Ok(note(invocation, lines(&changes)))
}

/// A package with newer versions.
struct Outdated {
    name: String,
    locked: String,
    /// The highest version that the manifests take.
    fits: String,
    /// The highest version of all.
    latest: String,
}

/// `rt outdated`.
pub fn outdated(invocation: &Invocation) -> Output {
    shown(invocation, newer(invocation))
}

/// The packages of a lock with newer versions.
fn with_newer(session: &mut Session, lock: &Lock) -> Result<Vec<Outdated>, ProjectError> {
    let mut latest = BTreeMap::new();
    // One whose versions are all retracted stays at its own, and the others may move.
    let mut moving = BTreeSet::new();
    for package in &lock.packages {
        let Some(registry) = package.source.strip_prefix(REGISTRY) else {
            moving.insert(package.name.clone());
            continue;
        };
        if let Some(version) = usable(&mut session.registries, registry, &package.name)? {
            latest.insert(&package.name, version);
            moving.insert(package.name.clone());
        }
    }
    let fitting = session.resolved(&Update::Only(moving))?;
    let mut found = Vec::new();
    for package in &lock.packages {
        let Some(latest) = latest.remove(&package.name) else { continue };
        let Some(locked) = Version::parse(&package.version) else { continue };
        let fits = fitting.packages.iter().find(|one| one.name == package.name);
        // What is older than the locked one is not for it: a pre-release may be after every other version.
        let fits = fits.and_then(|one| Version::parse(&one.version)).filter(|fits| *fits > locked);
        let fits = fits.unwrap_or_else(|| locked.clone());
        let latest = latest.max(fits.clone());
        if latest > locked {
            let (name, locked) = (package.name.clone(), package.version.clone());
            found.push(Outdated { name, locked, fits: fits.to_string(), latest: latest.to_string() });
        }
    }
    Ok(found)
}

fn newer(invocation: &Invocation) -> Done {
    let project = project(invocation)?;
    let mut session = open(invocation, &project)?;
    let (lock, _) = session.ready()?;
    let found = with_newer(&mut session, &lock)?;
    if invocation.has("--json") {
        let one = |one: &Outdated| {
            let pairs =
                [("name", &one.name), ("locked", &one.locked), ("compatible", &one.fits), ("latest", &one.latest)];
            object(pairs.map(|(key, text)| (key, Json::from(text.as_str()))))
        };
        return Ok(json(&Json::Array(found.iter().map(one).collect())));
    }
    if found.is_empty() {
        return Ok(note(invocation, "every package is at its latest version\n".to_owned()));
    }
    let title = Outdated {
        name: "package".to_owned(),
        locked: "locked".to_owned(),
        fits: "compatible".to_owned(),
        latest: "latest".to_owned(),
    };
    let rows: Vec<&Outdated> = [&title].into_iter().chain(&found).collect();
    let width = |cell: fn(&Outdated) -> &str| rows.iter().map(|row| cell(row).len()).max().unwrap_or(0);
    let (a, b, c) = (width(|row| &row.name), width(|row| &row.locked), width(|row| &row.fits));
    let line = |row: &&Outdated| format!("{:a$}  {:b$}  {:c$}  {}\n", row.name, row.locked, row.fits, row.latest);
    Ok(Output::text(rows.iter().map(line).collect()))
}

/// An object of JSON.
pub(super) fn object<const N: usize>(pairs: [(&str, Json); N]) -> Json {
    let mut out = Object::default();
    for (key, value) in pairs {
        out.insert(key, value);
    }
    Json::Object(out)
}

/// A value of JSON on a line of the standard output.
pub(super) fn json(value: &Json) -> Output {
    Output::text(format!("{}\n", to_string(value).unwrap_or_default()))
}

/// `rt audit`.
pub fn audit(invocation: &Invocation) -> Output {
    shown(invocation, audited(invocation))
}

/// The advisories of the versions of a lock and of this version of rt, the most serious first, each with the version that
/// has it.
fn affecting(session: &mut Session, lock: &Lock) -> Result<Vec<(String, Advisory)>, ProjectError> {
    let mut by_registry: BTreeMap<&str, Vec<(&str, Version)>> = BTreeMap::new();
    for package in &lock.packages {
        if let (Some(registry), Some(version)) =
            (package.source.strip_prefix(REGISTRY), Version::parse(&package.version))
        {
            by_registry.entry(registry).or_default().push((&package.name, version));
        }
    }
    // What a registry says of rt counts when it is the one that the project uses by default.
    let default = session.place.registries().registry(None).unwrap_or(DEFAULT_REGISTRY).to_owned();
    if let Some(version) = Version::parse(env!("CARGO_PKG_VERSION")) {
        by_registry.entry(&default).or_default().push((PRODUCT, version));
    }
    let mut found = Vec::new();
    for (registry, packages) in by_registry {
        for advisory in session.registries.advisories(registry)? {
            let has = |(name, version): &&(&str, Version)| {
                *name == advisory.package && advisory.affected.range.contains(version)
            };
            if let Some((_, version)) = packages.iter().find(has) {
                found.push((version.to_string(), advisory));
            }
        }
    }
    found.sort_by(|(_, a), (_, b)| (b.severity, &a.package, &a.id).cmp(&(a.severity, &b.package, &b.id)));
    Ok(found)
}

fn audited(invocation: &Invocation) -> Done {
    let project = project(invocation)?;
    let mut session = open(invocation, &project)?;
    let (lock, _) = session.ready()?;
    if invocation.has("--provenance") {
        for package in &lock.packages {
            if let Some(registry) = package.source.strip_prefix(REGISTRY) {
                session.registries.check(registry, package)?;
            }
        }
        return Ok(origins(invocation, &lock));
    }
    let found = affecting(&mut session, &lock)?;
    // The values that it does not take are refused when the arguments are read.
    let limit = invocation.value("--deny").and_then(Severity::from_name).unwrap_or(Severity::High);
    let mut output = if invocation.has("--json") {
        let one = |(version, advisory): &(String, Advisory)| {
            let fixed = advisory.fixed.as_ref().map_or(Json::Null, |fixed| Json::from(fixed.to_string().as_str()));
            object([
                ("id", Json::from(advisory.id.as_str())),
                ("package", Json::from(advisory.package.as_str())),
                ("version", Json::from(version.as_str())),
                ("severity", Json::from(advisory.severity.name())),
                ("affected", Json::from(advisory.affected.text.as_str())),
                ("fixed", fixed),
                ("description", Json::from(advisory.description.as_str())),
            ])
        };
        json(&Json::Array(found.iter().map(one).collect()))
    } else {
        Output::text(found.iter().map(told).collect::<String>() + &native(invocation, &session)?)
    };
    if !invocation.has("--quiet") {
        let count = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let (advisories, packages) = (count(found.len(), "advisory", "advisories"), lock.packages.len());
        output.err = format!("{advisories} in {PRODUCT} and {}\n", count(packages, "package", "packages"));
    }
    if found.iter().any(|(_, advisory)| advisory.severity >= limit) {
        output.code = exit::FAILURE;
    }
    Ok(output)
}

/// `rt audit --provenance`: whether it is known where each package was built.
fn origins(invocation: &Invocation, lock: &Lock) -> Output {
    // The packages of this machine are of the project.
    let packages = lock.packages.iter().filter(|package| !package.source.starts_with("path+"));
    let state = |is_proven: bool| if is_proven { Provenance::Verified } else { Provenance::Unverified }.name();
    let mut rows: Vec<_> = packages.map(|one| (state(one.is_proven), &one.name, &one.version, &one.signer)).collect();
    // Those that ask for a look go first: `unverified` is before `verified`.
    rows.sort();
    if invocation.has("--json") {
        let one = |(state, name, version, signer): &(&str, &String, &String, &Option<String>)| {
            object([
                ("name", Json::from(name.as_str())),
                ("version", Json::from(version.as_str())),
                ("provenance", Json::from(*state)),
                ("signer", signer.as_deref().map_or(Json::Null, Json::from)),
            ])
        };
        return json(&Json::Array(rows.iter().map(one).collect()));
    }
    let width = Provenance::Unverified.name().len();
    let mut text = String::new();
    for (state, name, version, _) in rows {
        let _ = writeln!(text, "{state:width$}  {name} {version}");
    }
    Output::text(text)
}

/// The crates and the C libraries of the packages of this machine, a line for each one.
fn native(invocation: &Invocation, session: &Session) -> Result<String, ProjectError> {
    let mut found = BTreeSet::new();
    for local in &session.place.roots {
        let project = Project::find(&local.folder, Some(MANIFEST_FILE))?;
        found.extend(unsafety::listed(&project, network(invocation))?);
    }
    Ok(found.iter().flat_map(|line| [line.as_str(), "\n"]).collect())
}

fn told((version, advisory): &(String, Advisory)) -> String {
    let Advisory { id, package, affected, fixed, severity, description } = advisory;
    let fixed =
        fixed.as_ref().map_or_else(|| "no version corrects it".to_owned(), |fixed| format!("corrected in {fixed}"));
    format!("{id} {}: `{package}` {version}: {description}\n  affects {affected}; {fixed}\n", severity.name())
}

/// `rt vendor`.
pub fn vendor(invocation: &Invocation) -> Output {
    shown(invocation, vendored(invocation))
}

fn vendored(invocation: &Invocation) -> Done {
    let project = project(invocation)?;
    let given = invocation.arguments.first().map_or(VENDOR, String::as_str);
    let folder: PathBuf = Path::new(given).components().filter(|part| *part != Component::CurDir).collect();
    let is_inside = folder.components().all(|part| matches!(part, Component::Normal(_)));
    if !is_inside || folder.as_os_str().is_empty() {
        return usage(format!("`{given}` is not a folder inside the project"));
    }
    let mut session = open(invocation, &project)?;
    let root = session.place.root.clone();
    let names: BTreeSet<String> = session.vendor(&root.join(&folder))?.into_iter().collect();
    let path = root.join(MANIFEST_FILE);
    let failed = |error| ProjectError::Missing(format!("cannot write `{}`: {error}", path.display()));
    let text = fs::read_to_string(&path).map_err(failed)?;
    let shown = folder.display().to_string();
    let new = edit::set(&text, &[NEEDS, POLICY], VENDOR, &quoted(&shown)).map_err(ProjectError::Missing)?;
    if new != text {
        fs::write(&path, new).map_err(failed)?;
    }
    let noun = if names.len() == 1 { "package" } else { "packages" };
    Ok(note(invocation, format!("copied {} {noun} to `{shown}`\n", names.len())))
}
