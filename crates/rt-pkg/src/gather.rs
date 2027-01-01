//! The packages whose place is known before the versions are chosen: the members of the workspace, the folders and the
//! git repositories, read from the project down.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;
use std::rc::Rc;

use rt_names::MANIFEST_FILE;
use rtc_diag::{Code, Diagnostic};

use crate::archive::{Files, tree_checksum};
use crate::git::Repositories;
use crate::lock::{Lock, Package};
use crate::manifest::{Local, Manifest};
use crate::place::Place;
use crate::range::Requirement;
use crate::trouble::Trouble;
use crate::version::Version;
use crate::wanted::{Origin, Reference, Wanted};
use crate::workspace::{Workspace, relative};

/// A package that has one version: that of its place.
#[derive(Clone, Debug)]
pub(crate) struct Fixed {
    pub(crate) version: Version,
    pub(crate) needs: Vec<(String, Requirement)>,
    pub(crate) source: String,
    pub(crate) checksum: Option<String>,
}

/// How the commit of a git dependency is found.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Commits<'a> {
    /// The lock says it, and nothing else is asked.
    Locked(&'a Lock),
    /// The lock says it for the packages that do not change, and the repository for the others.
    Fetched(&'a Repositories, Option<&'a Lock>),
}

/// What the manifests of this machine say.
#[derive(Debug, Default)]
pub(crate) struct Gathered {
    /// The packages with a place.
    pub(crate) fixed: BTreeMap<String, Fixed>,
    /// The registry of each of the others that a manifest names.
    pub(crate) registries: BTreeMap<String, String>,
    /// The packages whose place the project gives.
    pub(crate) placed: BTreeSet<String>,
    /// What the project needs.
    pub(crate) roots: Vec<(String, Requirement)>,
    /// Whether the lock lacks a package of git with the address and the reference that a manifest gives.
    pub(crate) is_other: bool,
}

/// Where the paths of a manifest start, and who reads it.
#[derive(Clone)]
struct Base {
    local: Rc<Local>,
    workspace: Option<Rc<Workspace>>,
    is_root: bool,
}

/// A dependency to look at.
struct Need {
    name: String,
    wanted: Wanted,
    base: Base,
}

struct Gatherer<'a> {
    place: &'a Place,
    commits: Commits<'a>,
    out: Gathered,
    /// The source that was chosen for each name, and whether the project chose it.
    chosen: BTreeMap<String, (String, bool)>,
    pending: VecDeque<Need>,
}

/// The source of a git dependency without its commit.
pub(crate) fn git_source(address: &str, reference: &Reference) -> String {
    let query = reference.pair().map(|(key, value)| format!("?{key}={value}")).unwrap_or_default();
    format!("git+{address}{query}")
}

/// The diagnostic of a package that others want from two places.
pub(crate) fn two_places(name: &str, one: &str, other: &str) -> Diagnostic {
    let help = "Name in the `rt.toml` of the project the one that everybody uses.";
    let found = Code::DepConflict.diagnostic(format!("`{name}` comes from two places"));
    found.note(one.to_owned()).note(other.to_owned()).help(help)
}

/// Reads the manifests from those of the project down.
pub(crate) fn gather(place: &Place, commits: Commits<'_>) -> Result<Gathered, Trouble> {
    let mut gatherer =
        Gatherer { place, commits, out: Gathered::default(), chosen: BTreeMap::new(), pending: VecDeque::new() };
    let workspace = place.workspace.clone().map(Rc::new);
    for local in &place.roots {
        let base = Base { local: Rc::new(local.clone()), workspace: workspace.clone(), is_root: true };
        let all = local.manifest.needs.iter().chain(&local.manifest.dev_needs);
        let needs = gatherer.look(all, &base)?;
        gatherer.out.roots.extend(needs);
    }
    while let Some(need) = gatherer.pending.pop_front() {
        gatherer.settle(need)?;
    }
    Ok(gatherer.out)
}

impl Gatherer<'_> {
    /// Leaves the dependencies of a manifest to look at, and gives their requirements.
    fn look<'n>(
        &mut self,
        needs: impl Iterator<Item = &'n (String, Wanted)>,
        base: &Base,
    ) -> Result<Vec<(String, Requirement)>, Trouble> {
        let mut out = Vec::new();
        for (name, wanted) in needs.filter(|(_, wanted)| wanted.origin != Origin::Crate) {
            let (wanted, base) = inherited(name, wanted, base)?;
            out.push((name.clone(), wanted.requirement.clone()));
            self.pending.push_back(Need { name: name.clone(), wanted, base });
        }
        Ok(out)
    }

    /// Gives a dependency its place.
    fn settle(&mut self, need: Need) -> Result<(), Trouble> {
        let Need { name, wanted, base } = need;
        match &wanted.origin {
            Origin::Registry(registry) => {
                let manifest = if base.is_root { self.place.registries() } else { &base.local.manifest };
                let address = manifest.registry(registry.as_deref()).ok_or_else(|| {
                    let registry = registry.as_deref().unwrap_or_default();
                    Trouble::Missing(format!(
                        "`{name}` comes from the registry `{registry}`, which `[registries]` does not have"
                    ))
                })?;
                let address = address.trim_end_matches('/').to_owned();
                if self.choose(&name, &format!("registry+{address}"), base.is_root)? {
                    self.out.registries.insert(name, address);
                }
                Ok(())
            }
            Origin::Path(path) => self.folder(&name, &base.local.folder.join(path), &base),
            Origin::Git(address, reference) => self.git(&name, address, reference, &base),
            // `inherited` has put in its place what the workspace says.
            Origin::Workspace | Origin::Crate => Ok(()),
        }
    }

    /// Whether a source is new for a name. The one that the project gives wins; between two others nobody can choose.
    fn choose(&mut self, name: &str, source: &str, is_root: bool) -> Result<bool, Trouble> {
        match self.chosen.get(name) {
            None => {
                self.chosen.insert(name.to_owned(), (source.to_owned(), is_root));
                self.out.placed.extend(is_root.then(|| name.to_owned()));
                Ok(true)
            }
            Some((given, by_root)) if given == source || (*by_root && !is_root) => Ok(false),
            Some((given, _)) => Err(two_places(name, given, source).into()),
        }
    }

    /// The package of a folder.
    fn folder(&mut self, name: &str, folder: &Path, base: &Base) -> Result<(), Trouble> {
        let local = Local::read(folder)?;
        let path = relative(&self.place.root, &local.folder).unwrap_or_default();
        let source = format!("path+{path}");
        if !self.choose(name, &source, base.is_root)? {
            return Ok(());
        }
        let version = named(&local.manifest, name, &local.folder.display().to_string()).map_err(Trouble::Missing)?;
        let workspace = Workspace::find(&local.folder)?.map(Rc::new);
        let base = Base { local: Rc::new(local), workspace, is_root: false };
        let local = Rc::clone(&base.local);
        let needs = self.look(local.manifest.needs.iter(), &base)?;
        self.out.fixed.insert(name.to_owned(), Fixed { version, needs, source, checksum: None });
        Ok(())
    }

    /// The package of a git repository.
    fn git(&mut self, name: &str, address: &str, reference: &Reference, base: &Base) -> Result<(), Trouble> {
        let start = git_source(address, reference);
        if !self.choose(name, &start, base.is_root)? {
            return Ok(());
        }
        let is_it = |package: &&Package| {
            package.name == name && package.source.rsplit_once('#').is_some_and(|(source, _)| source == start)
        };
        let (Commits::Locked(lock) | Commits::Fetched(_, Some(lock))) = self.commits else {
            return self.fetched(name, address, reference, None, base);
        };
        let locked = lock.packages.iter().find(is_it);
        match (self.commits, locked) {
            (Commits::Locked(_), None) => {
                self.out.is_other = true;
                Ok(())
            }
            (Commits::Locked(_), Some(package)) => {
                let needs = package.dependencies.iter().map(|need| (need.clone(), Requirement::any())).collect();
                let version = Version::parse(&package.version).unwrap_or(Version::new([0; 3]));
                let (source, checksum) = (package.source.clone(), package.checksum.clone());
                self.out.fixed.insert(name.to_owned(), Fixed { version, needs, source, checksum });
                Ok(())
            }
            (Commits::Fetched(..), locked) => {
                let commit = locked.and_then(|package| package.source.rsplit_once('#')).map(|(_, commit)| commit);
                self.fetched(name, address, reference, commit, base)
            }
        }
    }

    /// The package of a commit of a repository: the one of the lock, or the one that the reference names now.
    fn fetched(
        &mut self,
        name: &str,
        address: &str,
        reference: &Reference,
        locked: Option<&str>,
        base: &Base,
    ) -> Result<(), Trouble> {
        let Commits::Fetched(repositories, _) = self.commits else { return Ok(()) };
        let commit = match locked {
            Some(commit) => commit.to_owned(),
            None => repositories.commit(address, reference)?,
        };
        let files = repositories.files(address, &commit)?;
        let manifest = packed_manifest(&files, name, address)?;
        let version = named(&manifest, name, address).map_err(|message| Trouble::of(Code::DepArchive, message))?;
        let (source, checksum) = (format!("{}#{commit}", git_source(address, reference)), Some(tree_checksum(&files)));
        // Its registries are its own, and it has no folder that a path could start from.
        let local = Rc::new(Local { folder: base.local.folder.clone(), manifest });
        let base = Base { local: Rc::clone(&local), workspace: None, is_root: false };
        let needs = self.look(local.manifest.needs.iter(), &base)?;
        self.out.fixed.insert(name.to_owned(), Fixed { version, needs, source, checksum });
        Ok(())
    }
}

/// What a dependency asks for once the workspace has said its part, and where its path starts.
fn inherited(name: &str, wanted: &Wanted, base: &Base) -> Result<(Wanted, Base), Trouble> {
    if wanted.origin != Origin::Workspace {
        return Ok((wanted.clone(), base.clone()));
    }
    let alone = || Trouble::Missing(format!("`{name}` asks for `workspace = true` and its project is in no workspace"));
    let workspace = base.workspace.as_ref().ok_or_else(alone)?;
    let root = Base { local: Rc::new(workspace.root.clone()), ..base.clone() };
    if let Some(member) = workspace.member(name) {
        let origin = Origin::Path(workspace.path(member));
        return Ok((Wanted { origin, requirement: wanted.requirement.clone() }, root));
    }
    let shared = workspace.shared(name).filter(|shared| shared.origin != Origin::Workspace);
    let missing = || {
        let message = "is neither a member of the workspace nor a package of `[workspace.dependencies]`";
        Trouble::Missing(format!("`{name}` {message}"))
    };
    Ok((shared.ok_or_else(missing)?.clone(), root))
}

/// The version of a manifest, whose package has the name that is expected.
fn named(manifest: &Manifest, name: &str, place: &str) -> Result<Version, String> {
    match &manifest.package {
        Some((given, version)) if given == name => Ok(version.clone()),
        Some((given, _)) => Err(format!("the package of `{place}` is `{given}`, not `{name}`")),
        None => Err(format!("in `{place}`, `[package]` has no `name`")),
    }
}

/// The manifest of a package that comes from another machine, which depends on nothing of that machine.
///
/// # Errors
///
/// When it has none, or one that is wrong.
pub(crate) fn packed_manifest(files: &Files, name: &str, place: &str) -> Result<Manifest, Trouble> {
    let wrong = |why: &str| Trouble::of(Code::DepArchive, format!("the package `{name}` of `{place}` {why}"));
    let bytes = files.get(MANIFEST_FILE).ok_or_else(|| wrong("has no `rt.toml`"))?;
    let text = std::str::from_utf8(bytes).map_err(|_| wrong("has an `rt.toml` that is not UTF-8"))?;
    let manifest = Manifest::parse(text, &format!("{name}/{MANIFEST_FILE}"))?;
    let is_local = |(_, wanted): &&(String, Wanted)| matches!(wanted.origin, Origin::Path(_) | Origin::Workspace);
    match manifest.needs.iter().find(is_local) {
        Some((need, _)) => Err(wrong(&format!("needs `{need}` from a folder that only its author has"))),
        None => Ok(manifest),
    }
}
