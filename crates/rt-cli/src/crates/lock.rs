//! The crates of the registry of Rust in `rt.lock` (059 FR-004): `Cargo.lock` is in a folder that nobody commits, so
//! their versions and checksums go from one to the other.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use rt_pkg::archive::CHECKSUM;
use rt_pkg::lock::{Crate, Lock, quoted};
use rt_project::project::ProjectError;
use rt_toml::tree::{self, Table, Value};
use rtc_diag::Code;
use rtc_link::sbom;

use super::cargo::Cargo;
use super::{unwritten, write, wrong};

const FILE: &str = "Cargo.lock";
/// The registry of Rust, as cargo names it in its lock.
const REGISTRY: &str = "registry+https://github.com/rust-lang/crates.io-index";

fn text<'t>(table: &'t Table, key: &str) -> Option<&'t str> {
    match &table.get(key)?.value {
        Value::String(text) => Some(text),
        _ => None,
    }
}

/// The crates of the registry in the lock of cargo.
pub(super) fn locked(folder: &Path) -> BTreeSet<Crate> {
    let root = fs::read_to_string(folder.join(FILE)).ok().and_then(|text| tree::parse(&text).ok());
    let Some(Value::Array(all)) = root.as_ref().and_then(|root| root.get("package")).map(|item| &item.value) else {
        return BTreeSet::new();
    };
    let one = |table: &Table| {
        text(table, "source").filter(|source| source.starts_with("registry+"))?;
        let checksum = format!("{CHECKSUM}{}", text(table, "checksum")?);
        Some(Crate { name: text(table, "name")?.to_owned(), version: text(table, "version")?.to_owned(), checksum })
    };
    let tables = all.iter().filter_map(|item| if let Value::Table(table) = &item.value { Some(table) } else { None });
    tables.filter_map(one).collect()
}

/// Gives cargo the versions of `rt.lock` when its own lock has others. Without any, cargo chooses again.
pub(super) fn restore(root: &Path, folder: &Path) -> Result<(), ProjectError> {
    let lock = Lock::read(root)?.unwrap_or_default();
    let wanted: BTreeSet<Crate> = lock.crates.into_iter().collect();
    if wanted == locked(folder) {
        return Ok(());
    }
    let mut out = "version = 4\n".to_owned();
    for one in &wanted {
        let checksum = one.checksum.trim_start_matches(CHECKSUM);
        // Writing to a string cannot fail.
        let _ = write!(
            out,
            "\n[[package]]\nname = {}\nversion = {}\nsource = \"{REGISTRY}\"\nchecksum = {}\n",
            quoted(&one.name),
            quoted(&one.version),
            quoted(checksum)
        );
    }
    write(&folder.join(FILE), &out)
}

/// Writes in `rt.lock` the crates that cargo chose.
pub(super) fn keep(root: &Path, chosen: BTreeSet<Crate>, is_locked: bool) -> Result<(), ProjectError> {
    let old = Lock::read(root)?;
    if old.as_ref().map_or_else(BTreeSet::new, |lock| lock.crates.iter().cloned().collect()) == chosen {
        return Ok(());
    }
    if is_locked {
        let message = "`rt.lock` does not have the crates that the project needs";
        return Err(wrong(Code::DepLocked.diagnostic(message)));
    }
    let lock = Lock { crates: chosen.into_iter().collect(), ..old.unwrap_or_default() };
    lock.write(root).map_err(|error| unwritten(&root.join(rt_names::LOCK_FILE), &error))
}

/// The crates of the registry that a build has, for the bill of materials.
pub(super) fn listed(cargo: &Cargo) -> Vec<sbom::Crate> {
    let locked = locked(&cargo.folder);
    let public = cargo.packages.iter().filter(|package| package.is_public);
    let one = |package: &super::cargo::Package| {
        let found = locked.iter().find(|one| one.name == package.name && one.version == package.version)?;
        Some(sbom::Crate {
            name: package.name.clone(),
            version: package.version.clone(),
            checksum: found.checksum.trim_start_matches(CHECKSUM).to_owned(),
            license: Some(package.license.clone()).filter(|license| !license.is_empty()),
        })
    };
    public.filter_map(one).collect()
}
