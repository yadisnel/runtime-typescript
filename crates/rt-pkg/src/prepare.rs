//! What every command that reads the packages does first: the lock is right, and its packages are on this machine with
//! the content that it says.

use std::path::{Path, PathBuf};
use std::{fs, io, process};

use rtc_diag::Code;

use crate::archive::{Files, tree_checksum, unpack};
use crate::gather::packed_manifest;
use crate::git::Repositories;
use crate::lock::{Lock, Package};
use crate::manifest::Local;
use crate::place::Place;
use crate::registry::Registries;
use crate::resolve::{Update, resolve, still};
use crate::store;
use crate::trouble::Trouble;
use crate::wanted::{Origin, Wanted};

/// What the command line says of the dependencies.
#[derive(Clone, Debug)]
pub struct Options {
    /// The cache of the user.
    pub cache: PathBuf,
    /// The network is not used.
    pub is_offline: bool,
    /// `rt.lock` may not change.
    pub is_locked: bool,
}

/// A change of the lock: a package that comes, goes or moves to another version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// The name of the package.
    pub name: String,
    /// The version it had.
    pub from: Option<String>,
    /// The version it has.
    pub to: Option<String>,
}

/// The dependencies of a project, with the means to change them.
#[derive(Debug)]
pub struct Session {
    /// The project or its workspace.
    pub place: Place,
    options: Options,
    /// The registries, with their connection.
    pub registries: Registries,
    repositories: Repositories,
}

/// What is different between two locks, by the names of the packages.
#[must_use]
pub fn changes(old: &Lock, new: &Lock) -> Vec<Change> {
    // Two commits of a repository may have the same version.
    let shown = |package: &Package| {
        let commit = package.source.strip_prefix("git+").and_then(|source| source.rsplit_once('#'));
        commit.map_or_else(
            || package.version.clone(),
            |(_, commit)| format!("{} ({})", package.version, commit.get(..7).unwrap_or(commit)),
        )
    };
    let find = |lock: &Lock, name: &str| lock.packages.iter().find(|one| one.name == name).map(shown);
    let mut names: Vec<&String> = old.packages.iter().chain(&new.packages).map(|package| &package.name).collect();
    names.sort();
    names.dedup();
    let change = |name: &String| Change { name: name.clone(), from: find(old, name), to: find(new, name) };
    names.into_iter().map(change).filter(|change| change.from != change.to).collect()
}

impl Session {
    /// The dependencies of the project of a folder.
    ///
    /// # Errors
    ///
    /// When a manifest is wrong.
    pub fn open(folder: &Path, options: Options) -> Result<Self, Trouble> {
        let place = Place::of(folder)?;
        let registries = Registries::new(options.cache.clone(), options.is_offline);
        let repositories = Repositories::new(options.cache.clone(), options.is_offline);
        Ok(Self { place, options, registries, repositories })
    }

    /// The lock of the project; empty when it has none.
    ///
    /// # Errors
    ///
    /// When it is wrong.
    pub fn lock(&self) -> Result<Lock, Trouble> {
        Lock::read(&self.place.root).map(Option::unwrap_or_default)
    }

    /// Makes the lock right and brings its packages. Gives the lock and what changed in it.
    ///
    /// # Errors
    ///
    /// When there is no right lock, or a package cannot be brought.
    pub fn ready(&mut self) -> Result<(Lock, Vec<Change>), Trouble> {
        let old = Lock::read(&self.place.root)?;
        let still = old.as_ref().map(|lock| still(&self.place, lock)).transpose()?.flatten();
        let lock = match still {
            Some(lock) => lock,
            None => resolve(&self.place, old.as_ref(), &Update::Nothing, &mut self.registries, &self.repositories)?,
        };
        self.keep(old.as_ref(), lock)
    }

    /// Chooses the versions again.
    ///
    /// # Errors
    ///
    /// When no choice fits, or a package cannot be brought.
    pub fn update(&mut self, update: &Update) -> Result<(Lock, Vec<Change>), Trouble> {
        let old = Lock::read(&self.place.root)?;
        let lock = resolve(&self.place, old.as_ref(), update, &mut self.registries, &self.repositories)?;
        self.keep(old.as_ref(), lock)
    }

    /// The lock that `update` would leave, without writing it.
    ///
    /// # Errors
    ///
    /// When no choice fits.
    pub fn resolved(&mut self, update: &Update) -> Result<Lock, Trouble> {
        let old = Lock::read(&self.place.root)?;
        resolve(&self.place, old.as_ref(), update, &mut self.registries, &self.repositories)
    }

    /// Brings the packages of a lock and writes it when it is not the one that was there.
    fn keep(&mut self, old: Option<&Lock>, lock: Lock) -> Result<(Lock, Vec<Change>), Trouble> {
        if self.place.registries().requires_provenance {
            proven(&lock)?;
        }
        let empty = Lock::default();
        let changes = changes(old.unwrap_or(&empty), &lock);
        let is_same = old.map_or(lock == empty, |old| old.text() == lock.text());
        if !is_same && self.options.is_locked {
            let mut found = Code::DepLocked.diagnostic("`rt.lock` is not what `rt.toml` asks for");
            for change in &changes {
                found = found.note(change.to_string());
            }
            return Err(found.into());
        }
        match self.place.vendor() {
            Some(vendor) if is_same => lock.packages.iter().try_for_each(|package| vendored(&vendor, package))?,
            Some(vendor) => {
                self.copy(&lock, &vendor)?;
            }
            None => lock.packages.iter().try_for_each(|package| self.bring(package))?,
        }
        if !is_same {
            let wrong = |error| Trouble::Missing(format!("cannot write `rt.lock`: {error}"));
            lock.write(&self.place.root).map_err(wrong)?;
        }
        Ok((lock, changes))
    }

    /// Brings a package to the cache, unless it is there with its content.
    fn bring(&mut self, package: &Package) -> Result<(), Trouble> {
        let Some(checksum) = &package.checksum else { return Ok(()) };
        let folder = store::folder(&self.options.cache, checksum);
        if store::holds(&folder, checksum) {
            return Ok(());
        }
        let files = self.fetch(package, checksum)?;
        store::put(&folder, checksum, &files).map_err(|error| unwritten(&folder, &error))
    }

    /// The files of a package from where it comes from, checked.
    fn fetch(&mut self, package: &Package, checksum: &str) -> Result<Files, Trouble> {
        let Package { name, version, source, .. } = package;
        let (files, place) = if let Some(address) = source.strip_prefix("registry+") {
            let archive = self.registries.archive(address, name, version, checksum)?;
            self.registries.check(address, package)?;
            let wrong = |why: String| Trouble::of(Code::DepArchive, format!("the package `{name}` {version} {why}"));
            let files = unpack(&archive).map_err(wrong)?;
            let is_git = |(_, wanted): &(String, Wanted)| matches!(wanted.origin, Origin::Git(..));
            if let Some((need, _)) = packed_manifest(&files, name, address)?.needs.iter().find(|need| is_git(need)) {
                return Err(wrong(format!("needs `{need}` from git, and a package of a registry needs only others")));
            }
            (files, address)
        } else {
            let (address, commit) = source.trim_start_matches("git+").rsplit_once('#').unwrap_or_default();
            let address = without_reference(address);
            let files = self.repositories.files(address, commit)?;
            if tree_checksum(&files) != *checksum {
                let message = format!("the commit {commit} of `{address}` is not the one of `rt.lock`");
                return Err(Trouble::of(Code::DepChecksum, message));
            }
            (files, address)
        };
        let manifest = packed_manifest(&files, name, place)?;
        match &manifest.package {
            Some((given, number)) if given == name && number.to_string() == *version => Ok(files),
            _ => {
                let message = format!("`{place}` gives as `{name}` {version} a package that says it is another");
                Err(Trouble::of(Code::DepArchive, message))
            }
        }
    }

    /// Copies the locked packages into a folder of the project, one folder for each name, and gives their names.
    ///
    /// # Errors
    ///
    /// When a package cannot be brought or written, or the folder has something else.
    pub fn vendor(&mut self, folder: &Path) -> Result<Vec<String>, Trouble> {
        // The packages come from the cache, not from the folder that is being written.
        if let Some(workspace) = &mut self.place.workspace {
            workspace.root.manifest.vendor = None;
        } else {
            self.place.roots[0].manifest.vendor = None;
        }
        let (lock, _) = self.ready()?;
        self.copy(&lock, folder)
    }

    /// Puts the packages of a lock in a folder, in the place of those that were there.
    fn copy(&mut self, lock: &Lock, folder: &Path) -> Result<Vec<String>, Trouble> {
        if !store::is_vendor(folder) {
            let message = "has files that `rt vendor` did not write; name another folder";
            return Err(Trouble::Missing(format!("`{}` {message}", folder.display())));
        }
        lock.packages.iter().try_for_each(|package| self.bring(package))?;
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        let new = folder.with_file_name(format!(".{name}.{}", process::id()));
        let written = |error: io::Error| unwritten(folder, &error);
        let names = self.fill(lock, &new).and_then(|names| {
            remove(folder)?;
            fs::rename(&new, folder)?;
            Ok(names)
        });
        if names.is_err() {
            remove(&new).map_err(written)?;
        }
        names.map_err(written)
    }

    /// Writes the packages of a lock in a new folder and gives their names.
    fn fill(&self, lock: &Lock, new: &Path) -> io::Result<Vec<String>> {
        fs::create_dir_all(new)?;
        let mut names = Vec::new();
        for package in &lock.packages {
            let Some(checksum) = &package.checksum else { continue };
            let files = store::files(&store::folder(&self.options.cache, checksum))?;
            let place = new.join(&package.name);
            fs::create_dir_all(place.parent().unwrap_or(new))?;
            store::put(&place, checksum, &files)?;
            names.push(package.name.clone());
        }
        Ok(names)
    }

    /// The name of the package that a folder or a repository has.
    ///
    /// # Errors
    ///
    /// When there is none.
    pub fn name_at(&self, wanted: &Wanted, folder: &Path) -> Result<String, Trouble> {
        match &wanted.origin {
            Origin::Path(path) => Local::read(&folder.join(path)).map(|local| local.name().to_owned()),
            Origin::Git(address, reference) => {
                let commit = self.repositories.commit(address, reference)?;
                let files = self.repositories.files(address, &commit)?;
                let manifest = packed_manifest(&files, "", address)?;
                Ok(manifest.package.map(|(name, _)| name).unwrap_or_default())
            }
            _ => Ok(String::new()),
        }
    }
}

/// Refuses the packages of others that nobody knows where they were built.
fn proven(lock: &Lock) -> Result<(), Trouble> {
    let is_wrong = |package: &&Package| !package.is_proven && !package.source.starts_with("path+");
    let wrong: Vec<&Package> = lock.packages.iter().filter(is_wrong).collect();
    let Some(first) = wrong.first() else { return Ok(()) };
    let message = format!("`{}` {} has no verified provenance", first.name, first.version);
    let others = wrong[1..].iter().map(|package| format!("nor has `{}` {}", package.name, package.version));
    Err(others.fold(Code::DepProvenance.diagnostic(message), rtc_diag::Diagnostic::note).into())
}

/// Checks the content of a package of `rt vendor`.
fn vendored(vendor: &Path, package: &Package) -> Result<(), Trouble> {
    let folder = vendor.join(&package.name);
    if package.checksum.as_ref().is_none_or(|checksum| store::holds(&folder, checksum)) {
        return Ok(());
    }
    let message = format!("`{}` is not `{}` {} of `rt.lock`", folder.display(), package.name, package.version);
    let help = "Restore the folder from your repository, or write it again with `rt vendor`.";
    Err(Code::DepChecksum.diagnostic(message).help(help).into())
}

/// The address of a git source without the reference that `rt.toml` asked for.
fn without_reference(source: &str) -> &str {
    let is_ours = |query: &str| ["tag=", "rev=", "branch="].iter().any(|key| query.starts_with(key));
    source.rsplit_once('?').filter(|(_, query)| is_ours(query)).map_or(source, |(address, _)| address)
}

fn unwritten(folder: &Path, error: &io::Error) -> Trouble {
    Trouble::Missing(format!("cannot write `{}`: {error}", folder.display()))
}

/// Removes a folder that may not exist.
fn remove(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

impl std::fmt::Display for Change {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = &self.name;
        match (&self.from, &self.to) {
            (None, Some(to)) => write!(f, "added {name} {to}"),
            (Some(from), None) => write!(f, "removed {name} {from}"),
            (from, to) => {
                let text = |version: &Option<String>| version.clone().unwrap_or_default();
                write!(f, "updated {name} {} → {}", text(from), text(to))
            }
        }
    }
}
