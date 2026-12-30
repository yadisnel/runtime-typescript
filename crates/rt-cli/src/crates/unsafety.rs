//! The native code that a program links, with how much of it is `unsafe` (056 FR-010).

use std::fs;
use std::path::Path;

use rt_project::project::{Project, ProjectError, toolchain};
use rtc_ffi::statics::unsafes;

use super::cargo::Package;
use super::needs::{CALLERS, libraries, needs};
use super::{Network, WRAPPER, prepared, sources};

/// The folder of the crates of rt, from that of the toolchain.
const OWN: &str = "crates";

/// The lines of the crates and of the C libraries of a project.
///
/// # Errors
///
/// When the manifest is wrong, or cargo cannot say which crates take part.
pub fn listed(project: &Project, network: Network) -> Result<Vec<String>, ProjectError> {
    let (own, of_c) = (needs(project)?, libraries(project)?);
    if own.is_empty() && of_c.is_empty() {
        return Ok(Vec::new());
    }
    let cargo = prepared(project, network)?;
    // What rt writes and what the toolchain has are not of the project.
    let root = project.root();
    let not_its = [root.join(WRAPPER), project.folder.join(CALLERS), toolchain().join(OWN)];
    let not_its: Vec<_> = not_its.iter().filter_map(|folder| fs::canonicalize(folder).ok()).collect();
    let packages = cargo.iter().flat_map(|cargo| &cargo.packages);
    let mut out: Vec<String> = packages.filter_map(|package| line(package, &not_its)).collect();
    out.sort();
    out.extend(of_c.values().map(|library| format!("library {} (C)", library.name)));
    Ok(out)
}

/// The line of a crate; none for one in a folder of `not_its`.
fn line(package: &Package, not_its: &[impl AsRef<Path>]) -> Option<String> {
    let folder = package.manifest.parent()?;
    let real = fs::canonicalize(folder).ok()?;
    if not_its.iter().any(|other| real.starts_with(other)) {
        return None;
    }
    let mut paths = Vec::new();
    sources(&folder.join("src"), &mut paths);
    let count: usize = paths.iter().filter_map(|path| fs::read_to_string(path).ok()).map(|text| unsafes(&text)).sum();
    Some(format!("crate {} {} (unsafe: {count})", package.name, package.version))
}
