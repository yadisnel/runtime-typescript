//! From the manifests to `rt.lock`: the packages with a place, the versions of the others and
//! what stays of the lock that was there.

use std::collections::{BTreeMap, BTreeSet};

use rtc_diag::{Code, Diagnostic};
use rtc_resolve::npm;

use crate::gather::{Commits, Fixed, Gathered, gather, two_places};
use crate::git::Repositories;
use crate::lock::{Lock, Package};
use crate::place::Place;
use crate::pubgrub::{Conflict, Failure, Provider, solve};
use crate::range::Requirement;
use crate::registry::{Registries, Release};
use crate::trouble::Trouble;
use crate::verify::Provenance;
use crate::version::Version;

/// What may leave the versions of the lock.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Update {
    /// Nothing: a version stays while it fits.
    #[default]
    Nothing,
    /// Everything.
    All,
    /// The packages with these names.
    Only(BTreeSet<String>),
    /// A package, to a version.
    Precise(String, Version),
}

impl Update {
    /// Whether the version of a package stays while it fits.
    fn keeps(&self, name: &str) -> bool {
        match self {
            Self::Nothing => true,
            Self::All => false,
            Self::Only(names) => !names.contains(name),
            Self::Precise(moved, _) => moved != name,
        }
    }
}

/// Where the versions of the packages of the registries come from.
enum Shelf<'a> {
    /// The registries.
    Open(&'a mut Registries),
    /// The lock, which has one of each.
    Locked(&'a Lock),
}

/// What the choice of the versions reads.
struct Source<'a> {
    gathered: Gathered,
    shelf: Shelf<'a>,
    /// The version of the lock of each package that stays while it fits.
    kept: BTreeMap<String, Version>,
    releases: BTreeMap<String, Vec<Release>>,
}

/// The version of rt that runs, which the packages may ask for.
fn own_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Version::new([0; 3]))
}

/// What a registry without a package means.
fn not_there(registry: &str, name: &str) -> Diagnostic {
    let message = format!("the registry `{registry}` does not have `{name}`");
    match npm::note(name) {
        Some(note) => Code::DepNpm.diagnostic(message).note(note),
        None => Code::DepNotFound.diagnostic(message),
    }
}

impl Source<'_> {
    fn registry(&self, name: &str) -> &str {
        self.gathered.registries.get(name).map_or("", String::as_str)
    }

    /// The versions of a package of a registry that this rt can use: the one that stays, then those without a label from
    /// the highest down, and those with one after them.
    fn open(&mut self, name: &str) -> Result<Vec<Version>, Trouble> {
        let registry = self.registry(name).to_owned();
        let Shelf::Open(registries) = &mut self.shelf else { return Ok(Vec::new()) };
        let releases = registries.releases(&registry, name)?.ok_or_else(|| not_there(&registry, name))?;
        let (own, kept) = (own_version(), self.kept.get(name));
        let is_kept = |version: &Version| kept == Some(version);
        let fits = |one: &&Release| (one.rt.range.contains(&own) && !one.is_yanked) || is_kept(&one.version);
        let mut versions: Vec<Version> = releases.iter().filter(fits).map(|one| one.version.clone()).collect();
        versions.sort_by(|a, b| (is_kept(b), !b.is_pre(), b).cmp(&(is_kept(a), !a.is_pre(), a)));
        self.releases.insert(name.to_owned(), releases);
        Ok(versions)
    }

    fn release(&self, name: &str, version: &Version) -> Option<&Release> {
        self.releases.get(name)?.iter().find(|release| release.version == *version)
    }

    /// The entry of the lock of a package that was chosen.
    fn entry(&self, name: &str, version: &Version) -> Option<Package> {
        let dependencies = |needs: &[(String, Requirement)]| {
            needs.iter().map(|(need, _)| need.clone()).collect::<BTreeSet<_>>().into_iter().collect()
        };
        if let Some(Fixed { version, needs, source, checksum }) = self.gathered.fixed.get(name) {
            let (source, checksum) = (source.clone(), checksum.clone());
            let (name, version) = (name.to_owned(), version.to_string());
            let dependencies = dependencies(needs);
            return Some(Package { name, version, source, checksum, signer: None, is_proven: false, dependencies });
        }
        if let Shelf::Locked(lock) = &self.shelf {
            let entry = lock.packages.iter().find(|package| package.name == name)?;
            let registry = self.gathered.registries.get(name);
            let is_same = registry.is_none_or(|address| entry.source == format!("registry+{address}"));
            // One without the key that signed it is asked for again.
            let is_signed = entry.signer.is_some() || !entry.source.starts_with("registry+");
            return (is_same && is_signed).then(|| entry.clone());
        }
        let release = self.release(name, version)?;
        Some(Package {
            name: name.to_owned(),
            version: release.version.to_string(),
            source: format!("registry+{}", self.registry(name)),
            checksum: Some(release.checksum.clone()),
            signer: release.seal.as_ref().map(|seal| seal.signer.clone()),
            is_proven: release.seal.as_ref().is_some_and(|seal| seal.provenance == Provenance::Verified),
            dependencies: dependencies(&release.needs),
        })
    }

    /// Checks that the packages of the registries agree on the registry of each one that they need, unless the project
    /// gives its place.
    fn check_places(&self, versions: &BTreeMap<String, Version>) -> Result<(), Trouble> {
        let Gathered { fixed, placed, .. } = &self.gathered;
        for (name, version) in versions.iter().filter(|(name, _)| !fixed.contains_key(*name)) {
            let needs = self.release(name, version).map(|release| release.needs.as_slice()).unwrap_or_default();
            for (need, _) in needs.iter().filter(|(need, _)| !fixed.contains_key(need) && !placed.contains(need)) {
                let (given, own) = (self.registry(need), self.registry(name));
                if given != own {
                    return Err(two_places(need, &format!("registry+{given}"), &format!("registry+{own}")).into());
                }
            }
        }
        Ok(())
    }

    /// Checks the signatures of the versions that were chosen in the registries.
    fn verify(&mut self, versions: &BTreeMap<String, Version>) -> Result<(), Trouble> {
        let Shelf::Open(registries) = &mut self.shelf else { return Ok(()) };
        for (name, version) in versions {
            let release = self.releases.get(name).and_then(|all| all.iter().find(|one| one.version == *version));
            let registry = self.gathered.registries.get(name);
            if let (Some(release), Some(registry), None) = (release, registry, self.gathered.fixed.get(name)) {
                registries.verify(registry, name, release)?;
            }
        }
        Ok(())
    }
}

impl Provider for Source<'_> {
    type Error = Trouble;

    fn versions(&mut self, package: &str) -> Result<Vec<Version>, Trouble> {
        if let Some(fixed) = self.gathered.fixed.get(package) {
            return Ok(vec![fixed.version.clone()]);
        }
        if let Shelf::Locked(lock) = &self.shelf {
            let locked = lock.packages.iter().filter(|locked| locked.name == package);
            return Ok(locked.filter_map(|locked| Version::parse(&locked.version)).collect());
        }
        self.open(package)
    }

    fn needs(&mut self, package: &str, version: &Version) -> Result<Vec<(String, Requirement)>, Trouble> {
        if let Some(fixed) = self.gathered.fixed.get(package) {
            return Ok(fixed.needs.clone());
        }
        if let Shelf::Locked(lock) = &self.shelf {
            let locked = lock.packages.iter().find(|locked| locked.name == package);
            let needs = locked.map(|locked| locked.dependencies.clone()).unwrap_or_default();
            return Ok(needs.into_iter().map(|need| (need, Requirement::any())).collect());
        }
        let needs = self.release(package, version).map(|release| release.needs.clone()).unwrap_or_default();
        // A package of a registry gets what it needs from the same one, unless the project says another place.
        let registry = self.registry(package).to_owned();
        for (need, _) in &needs {
            self.gathered.registries.entry(need.clone()).or_insert_with(|| registry.clone());
        }
        Ok(needs)
    }
}

/// The diagnostic of a conflict: each requirement with the packages that lead to it.
fn explained(conflict: &Conflict, source: &Source<'_>) -> Diagnostic {
    let name = &conflict.package;
    let chain = |(path, text): &(Vec<String>, String)| {
        let start = if path.is_empty() { "rt.toml".to_owned() } else { path.join(" → ") };
        format!("{start} → {name} {text}")
    };
    let texts: BTreeSet<&String> = conflict.chains.iter().map(|(_, text)| text).collect();
    let releases = source.releases.get(name).map(Vec::as_slice).unwrap_or_default();
    let highest = releases.iter().filter(|release| !release.is_yanked).max_by(|a, b| a.version.cmp(&b.version));
    let is_alone = texts.len() < 2 && !source.gathered.fixed.contains_key(name);
    let mut found = if is_alone {
        let text = texts.first().map_or("*", |text| text.as_str());
        let mut found = Code::DepNotFound.diagnostic(format!("no version of `{name}` is `{text}`"));
        if let Some(highest) = highest {
            found = found.note(format!("the highest version is {}", highest.version));
            if !highest.rt.range.contains(&own_version()) {
                found = found.note(format!("it needs rt {}, and this is {}", highest.rt, own_version()));
            }
        }
        found
    } else {
        Code::DepConflict.diagnostic(format!("no version of `{name}` fits every requirement"))
    };
    for one in &conflict.chains {
        found = found.note(chain(one));
    }
    match source.gathered.fixed.get(name) {
        Some(fixed) => found.note(format!("`{name}` is {} in {}", fixed.version, fixed.source)),
        None => found,
    }
}

/// Chooses the versions and writes them as a lock.
fn chosen(mut source: Source<'_>, more: Option<(String, Requirement)>) -> Result<Option<Lock>, Trouble> {
    let roots: Vec<_> = source.gathered.roots.iter().cloned().chain(more).collect();
    let versions = match solve(&mut source, &roots) {
        Ok(versions) => versions,
        Err(Failure::Provider(trouble)) => return Err(trouble),
        Err(Failure::Conflict(conflict)) => return Err(explained(&conflict, &source).into()),
    };
    source.check_places(&versions)?;
    source.verify(&versions)?;
    let packages: Option<Vec<Package>> = versions.iter().map(|(name, version)| source.entry(name, version)).collect();
    Ok(packages.map(|packages| Lock { packages, crates: Vec::new() }))
}

/// The lock that the manifests ask for now, when one with the versions of `lock` is right: nobody is asked. It is the
/// same one, or it lacks what nobody needs any more.
///
/// # Errors
///
/// When a manifest is wrong.
pub fn still(place: &Place, lock: &Lock) -> Result<Option<Lock>, Trouble> {
    let gathered = gather(place, Commits::Locked(lock))?;
    if gathered.is_other {
        return Ok(None);
    }
    let source = Source { gathered, shelf: Shelf::Locked(lock), kept: BTreeMap::new(), releases: BTreeMap::new() };
    // What does not fit any more has to be chosen again.
    let found = chosen(source, None).ok().flatten();
    Ok(found.map(|new| Lock { crates: lock.crates.clone(), ..new }))
}

/// The version that `rt add` asks for when nobody says one: the highest that this rt can use.
///
/// # Errors
///
/// When the registry does not answer, does not have the package or has no version of it for this rt.
pub fn highest(registries: &mut Registries, registry: &str, name: &str) -> Result<Version, Trouble> {
    let none = || Trouble::of(Code::DepNotFound, format!("no version of `{name}` works with rt {}", own_version()));
    usable(registries, registry, name)?.ok_or_else(none)
}

/// The highest version of a package that this rt can use, without a label when there is one; none when all of them are
/// retracted or for another rt.
///
/// # Errors
///
/// When the registry does not answer or does not have the package.
pub fn usable(registries: &mut Registries, registry: &str, name: &str) -> Result<Option<Version>, Trouble> {
    let releases = registries.releases(registry, name)?.ok_or_else(|| not_there(registry, name))?;
    let own = own_version();
    let usable = releases.iter().filter(|one| one.rt.range.contains(&own) && !one.is_yanked).map(|one| &one.version);
    Ok(usable.max_by(|a, b| (!a.is_pre(), *a).cmp(&(!b.is_pre(), *b))).cloned())
}

/// Chooses the versions of every package. Those of the lock that was there stay while they fit and `update` lets them.
///
/// # Errors
///
/// When a manifest is wrong, a registry or a repository does not answer, or no choice of versions fits.
pub fn resolve(
    place: &Place,
    lock: Option<&Lock>,
    update: &Update,
    registries: &mut Registries,
    repositories: &Repositories,
) -> Result<Lock, Trouble> {
    let old = lock.cloned().unwrap_or_default();
    let (packages, crates) = (old.packages.into_iter().filter(|one| update.keeps(&one.name)).collect(), old.crates);
    let kept = Lock { packages, crates };
    let gathered = gather(place, Commits::Fetched(repositories, Some(&kept)))?;
    let version = |package: &Package| Some((package.name.clone(), Version::parse(&package.version)?));
    let source = Source {
        gathered,
        shelf: Shelf::Open(registries),
        kept: kept.packages.iter().filter_map(version).collect(),
        releases: BTreeMap::new(),
    };
    let precise = match update {
        Update::Precise(name, version) => Some((name.clone(), Requirement::exactly(version))),
        _ => None,
    };
    let lock = chosen(source, precise)?.unwrap_or_default();
    Ok(Lock { crates: kept.crates, ..lock })
}
