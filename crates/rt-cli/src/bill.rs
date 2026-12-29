//! What the bill of materials of an executable takes from its project (013 FR-011): the packages and the crates of
//! `rt.lock`, and the packages that the manifest gives by their folder, with the license that each one declares there.

use std::collections::BTreeMap;

use rt_names::MANIFEST_FILE;
use rt_project::project::{Project, ProjectError};
use rtc_link::sbom::{Crate, Package};

use crate::lock::{CHECKSUM, Lock};

/// The packages and the crates of a project.
#[derive(Clone, Debug, Default)]
pub struct Parts {
    /// The packages, by name.
    pub packages: Vec<Package>,
    /// The crates.
    pub crates: Vec<Crate>,
}

/// The parts of `project`.
///
/// # Errors
///
/// When `rt.lock` or the manifest of a package cannot be read or has something wrong.
pub fn parts(project: &Project) -> Result<Parts, ProjectError> {
    let lock = Lock::read(&project.folder)?.unwrap_or_default();
    let mut packages: BTreeMap<String, Package> = BTreeMap::new();
    for (name, path) in project.packages_by_path() {
        let found = Project::find(&project.folder.join(path), Some(MANIFEST_FILE))?;
        let text = |key: &str| Some(found.manifest.text(key)).filter(|text| !text.is_empty()).map(str::to_owned);
        let package = Package {
            name: name.to_owned(),
            version: text("package.version").unwrap_or_default(),
            source: format!("path+{path}"),
            checksum: None,
            license: text("package.license"),
        };
        packages.insert(name.to_owned(), package);
    }
    for locked in lock.packages {
        let license = packages.remove(&locked.name).and_then(|package| package.license);
        let checksum = locked.checksum.as_deref().map(digits);
        let package = Package { name: locked.name, version: locked.version, source: locked.source, checksum, license };
        packages.insert(package.name.clone(), package);
    }
    let of_lock = |found: crate::lock::Crate| Crate {
        name: found.name,
        version: found.version,
        checksum: digits(&found.checksum),
        license: None,
    };
    Ok(Parts { packages: packages.into_values().collect(), crates: lock.crates.into_iter().map(of_lock).collect() })
}

/// The hexadecimal digits of a checksum of the lock.
fn digits(checksum: &str) -> String {
    checksum.strip_prefix(CHECKSUM).unwrap_or(checksum).to_owned()
}
