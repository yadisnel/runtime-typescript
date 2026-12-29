//! What the bill of materials of an executable takes from its project (013 FR-011): the packages that its code reaches,
//! with the license that each one declares, and the crates of `rt.lock`.

use std::fs;

use rt_names::MANIFEST_FILE;
use rt_pkg::archive::CHECKSUM;
use rt_pkg::lock::Lock;
use rt_pkg::manifest::Local;
use rt_pkg::store::user_cache;
use rt_pkg::workspace::relative;
use rt_project::project::{Project, ProjectError};
use rtc_link::sbom::{Crate, Package};

/// The packages and the crates of a project.
#[derive(Clone, Debug, Default)]
pub struct Parts {
    /// The packages, by name.
    pub packages: Vec<Package>,
    /// The crates.
    pub crates: Vec<Crate>,
}

/// The parts of `project`. A package that only its tests need is not one of them.
///
/// # Errors
///
/// When `rt.lock` or the manifest of a package cannot be read or has something wrong.
pub fn parts(project: &Project) -> Result<Parts, ProjectError> {
    let place = project.place()?;
    let mut local: Local = project.local();
    local.manifest.dev_needs.clear();
    let reached = place.reached(&local, user_cache().as_deref())?;
    let lock = Lock::read(&place.root)?.unwrap_or_default();
    let mut packages = Vec::with_capacity(reached.found.len());
    for (name, found) in reached.found {
        let path = found.folder.join(MANIFEST_FILE);
        let text = fs::read_to_string(&path)
            .map_err(|error| ProjectError::Missing(format!("cannot read `{}`: {error}", path.display())))?;
        let manifest = Project::of(&path, &text)?.manifest;
        let given = |key: &str| Some(manifest.text(key)).filter(|text| !text.is_empty()).map(str::to_owned);
        let license = given("package.license");
        packages.push(match lock.packages.iter().find(|package| package.name == name) {
            Some(locked) => Package {
                name,
                version: locked.version.clone(),
                source: locked.source.clone(),
                checksum: locked.checksum.as_deref().map(digits),
                license,
            },
            None => Package {
                name,
                version: given("package.version").unwrap_or_default(),
                source: format!("path+{}", relative(&place.root, &found.folder).unwrap_or_default()),
                checksum: None,
                license,
            },
        });
    }
    let of_lock = |found: rt_pkg::lock::Crate| Crate {
        name: found.name,
        version: found.version,
        checksum: digits(&found.checksum),
        license: None,
    };
    Ok(Parts { packages, crates: lock.crates.into_iter().map(of_lock).collect() })
}

/// The hexadecimal digits of a checksum of the lock.
fn digits(checksum: &str) -> String {
    checksum.strip_prefix(CHECKSUM).unwrap_or(checksum).to_owned()
}
