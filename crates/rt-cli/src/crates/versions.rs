//! The versions of the crates of the registry of Rust: `rt add`, `rt remove` and `rt update` change them in `rt.lock`
//! (059 FR-004).

use std::collections::BTreeSet;

use rt_pkg::lock::{Crate, Lock};
use rt_pkg::prepare::Change;
use rt_pkg::resolve::Update;
use rt_project::project::{Project, ProjectError};

use super::needs::{needs, shared};
use super::{Network, lock, prepared};

/// What is different between two locks, by the names of the crates; one may have several versions.
fn changes(old: &BTreeSet<Crate>, new: &BTreeSet<Crate>) -> Vec<Change> {
    let versions = |all: &BTreeSet<Crate>, name: &str| {
        let found: Vec<&str> = all.iter().filter(|one| one.name == name).map(|one| one.version.as_str()).collect();
        (!found.is_empty()).then(|| found.join(", "))
    };
    let names: BTreeSet<&String> = old.iter().chain(new).map(|one| &one.name).collect();
    let change = |name: &String| Change { name: name.clone(), from: versions(old, name), to: versions(new, name) };
    names.into_iter().map(change).filter(|change| change.from != change.to).collect()
}

/// The crates of `rt.lock`.
///
/// # Errors
///
/// When the lock is wrong.
pub fn locked(project: &Project) -> Result<BTreeSet<Crate>, ProjectError> {
    Ok(Lock::read(&project.root())?.unwrap_or_default().crates.into_iter().collect())
}

/// Whether two manifests of a project name other crates.
///
/// # Errors
///
/// When a manifest is wrong.
pub fn are_other(old: &Project, new: &Project) -> Result<bool, ProjectError> {
    Ok(needs(old)? != needs(new)?)
}

/// Makes the crates of `rt.lock` those that the project asks for, with the highest versions that fit for the ones that
/// `update` names. Says what changed.
///
/// # Errors
///
/// When no version fits, or cargo cannot download the crates.
pub fn settle(project: &Project, network: Network, update: &Update) -> Result<Vec<Change>, ProjectError> {
    let old = locked(project)?;
    match prepared(project, network)? {
        Some(cargo) if *update != Update::Nothing => {
            cargo.update(update, network)?;
            lock::keep(&project.root(), lock::locked(&cargo.folder), network.is_locked)?;
        }
        Some(_) => {}
        None => release(project, network)?,
    }
    Ok(changes(&old, &locked(project)?))
}

/// Takes from `rt.lock` the crates of a project that no longer has any.
pub(super) fn release(project: &Project, network: Network) -> Result<(), ProjectError> {
    if locked(project)?.is_empty() || !shared(project)?.is_empty() {
        return Ok(());
    }
    lock::keep(&project.root(), BTreeSet::new(), network.is_locked)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(crates: &[(&str, &str)]) -> BTreeSet<Crate> {
        let one = |(name, version): &(&str, &str)| Crate {
            name: (*name).to_owned(),
            version: (*version).to_owned(),
            checksum: String::new(),
        };
        crates.iter().map(one).collect()
    }

    #[test]
    fn a_crate_with_two_versions_is_one_change() {
        let old = all(&[("same", "1.0.0"), ("two", "1.0.0"), ("gone", "0.1.0")]);
        let new = all(&[("same", "1.0.0"), ("two", "1.0.0"), ("two", "2.0.0"), ("new", "0.2.0")]);
        let text = |text: &str| Some(text.to_owned());
        let expected = [
            Change { name: "gone".to_owned(), from: text("0.1.0"), to: None },
            Change { name: "new".to_owned(), from: None, to: text("0.2.0") },
            Change { name: "two".to_owned(), from: text("1.0.0"), to: text("1.0.0, 2.0.0") },
        ];
        assert_eq!(changes(&old, &new), expected);
    }
}
