//! The package that a project publishes (061 `contracts/api-registry.md`, `rt publish`): the files that it takes, and its
//! manifest as whoever depends on it needs it, without folders of this machine.

use std::path::Path;
use std::{fs, io};

use rt_names::MANIFEST_FILE;
use rtc_resolve::glob::matches;

use crate::archive::{Files, check, checksum, pack};
use crate::edit;
use crate::manifest::Local;
use crate::name::{NO_SCOPE, parts};
use crate::place::Place;
use crate::range::Requirement;
use crate::trouble::Trouble;
use crate::version::Version;
use crate::wanted::{Origin, Wanted};

/// The files of a package that does not say which.
pub const INCLUDE: [&str; 3] = ["src/**", "README.md", "LICENSE*"];
/// The folders with what tools make, which are never published. What starts with a dot is not either.
pub(crate) const MADE: [&str; 2] = ["dist", "node_modules"];

/// A package ready to go to a registry.
#[derive(Clone, Debug)]
pub struct Packed {
    /// Its name, with its scope.
    pub name: String,
    /// Its version.
    pub version: Version,
    /// Its files.
    pub files: Files,
    /// The archive with them.
    pub archive: Vec<u8>,
    /// The checksum of the archive.
    pub checksum: String,
}

/// Why a package cannot be published.
#[derive(Debug)]
pub enum Unfit {
    /// Its files cannot be read.
    Disk(String),
    /// It is not what a registry takes.
    Package(String),
}

impl Packed {
    /// The package of a project of a place.
    ///
    /// # Errors
    ///
    /// Why it cannot be published.
    pub fn of(place: &Place, local: &Local) -> Result<Self, Unfit> {
        let unnamed = || Unfit::Package("a project without `[package]` cannot be published".to_owned());
        let (name, version) = local.manifest.package.clone().ok_or_else(unnamed)?;
        if parts(&name).0 == NO_SCOPE {
            let message = format!("`{name}` has no scope, and a registry takes names such as `@scope/{name}`");
            return Err(Unfit::Package(message));
        }
        let unread = |error: io::Error| Unfit::Disk(format!("cannot read `{}`: {error}", local.folder.display()));
        let mut files = Files::new();
        let include = local.manifest.include.as_deref();
        let usual = INCLUDE.map(str::to_owned);
        gather(&local.folder, "", include.unwrap_or(&usual), &mut files).map_err(unread)?;
        if files.is_empty() {
            return Err(Unfit::Package(format!("`{name}` has no file to publish")));
        }
        let text = fs::read_to_string(local.folder.join(MANIFEST_FILE)).map_err(unread)?;
        files.insert(MANIFEST_FILE.to_owned(), manifest(place, local, &text).map_err(Unfit::Package)?.into_bytes());
        let wrong = |why: String| Unfit::Package(format!("`{name}` {why}"));
        check(&files).map_err(wrong)?;
        let archive = pack(&files).map_err(wrong)?;
        Ok(Self { checksum: checksum(&archive), name, version, files, archive })
    }
}

/// Adds the files of a folder that a pattern takes.
fn gather(folder: &Path, prefix: &str, include: &[String], out: &mut Files) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        // No pattern takes a name that is not UTF-8.
        let Ok(name) = entry.file_name().into_string() else { continue };
        if name.starts_with('.') || (prefix.is_empty() && MADE.contains(&name.as_str())) {
            continue;
        }
        let (path, kind) = (format!("{prefix}{name}"), entry.file_type()?);
        if kind.is_dir() {
            gather(&entry.path(), &format!("{path}/"), include, out)?;
        } else if include.iter().any(|pattern| matches(pattern, &path)) {
            if !kind.is_file() {
                return Err(io::Error::other(format!("`{path}` is a link, and a package has only files")));
            }
            out.insert(path, fs::read(entry.path())?);
        }
    }
    Ok(())
}

/// The manifest of the published package. What it takes from its workspace is written as versions, and what only its
/// tests need is left out.
fn manifest(place: &Place, local: &Local, text: &str) -> Result<String, String> {
    let mut text = text.to_owned();
    for (name, _) in &local.manifest.dev_needs {
        text = edit::unset(&text, &["dev-dependencies"], name)?;
    }
    for (name, wanted) in &local.manifest.needs {
        let public = public(place, name, wanted)?;
        if public != *wanted {
            text = edit::set(&text, &["dependencies"], name, &public.to_string())?;
        }
    }
    Ok(text)
}

/// A dependency as others can have it.
fn public(place: &Place, name: &str, wanted: &Wanted) -> Result<Wanted, String> {
    let nowhere = |from: &str| {
        Err(format!("`{name}` comes from {from}, and who installs the package cannot have it: give it a `version` too"))
    };
    match &wanted.origin {
        Origin::Registry(None) | Origin::Crate => Ok(wanted.clone()),
        Origin::Registry(Some(registry)) => {
            let message = format!("`{name}` comes from the registry `{registry}` of this project");
            Err(format!("{message}, and a published package needs those of its own registry"))
        }
        Origin::Path(_) | Origin::Git(..) if wanted.requirement != Requirement::any() => {
            Ok(Wanted { origin: Origin::Registry(None), requirement: wanted.requirement.clone() })
        }
        Origin::Path(_) => nowhere("a folder of this machine"),
        Origin::Git(..) => nowhere("a repository of git"),
        Origin::Workspace => {
            let workspace = place.workspace.as_ref();
            let member = workspace.and_then(|all| all.member(name)).and_then(|local| local.manifest.package.as_ref());
            if let Some((_, version)) = member {
                return Ok(Wanted { origin: Origin::Registry(None), requirement: Requirement::compatible(version) });
            }
            match workspace.and_then(|all| all.shared(name)) {
                Some(shared) if shared.origin != Origin::Workspace => public(place, name, shared),
                _ => Err(format!("`{name}` is not in the workspace")),
            }
        }
    }
}

impl From<Trouble> for Unfit {
    fn from(trouble: Trouble) -> Self {
        Self::Disk(trouble.text())
    }
}
