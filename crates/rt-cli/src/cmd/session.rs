//! The packages of a command (059): they are on this machine before it reads the project.

use rt_pkg::place::Place;
use rt_pkg::prepare::{Change, Options, Session};
use rt_pkg::store::user_cache;
use rt_pkg::wanted::Origin;
use rt_project::project::{Project, ProjectError};

use crate::args::Invocation;
use crate::crates::{Network, declare};

/// The dependencies of a project, as the options of the command line let them change.
pub(super) fn open(invocation: &Invocation, project: &Project) -> Result<Session, ProjectError> {
    let none = || ProjectError::Missing("neither `XDG_CACHE_HOME` nor `HOME` is set".to_owned());
    let cache = user_cache().ok_or_else(none)?;
    let options = Options { cache, is_offline: invocation.offline(), is_locked: invocation.locked() };
    Session::open(&project.folder, options)
}

/// Whether there is something to lock.
fn has_packages(place: &Place) -> bool {
    let needs = place.roots.iter().flat_map(|local| local.manifest.needs.iter().chain(&local.manifest.dev_needs));
    needs.into_iter().any(|(_, wanted)| wanted.origin != Origin::Crate)
        || place.root.join(rt_names::LOCK_FILE).is_file()
}

/// What the options of the command line let cargo do.
pub(super) fn network(invocation: &Invocation) -> Network {
    Network { is_offline: invocation.offline(), is_locked: invocation.locked() }
}

/// A project with its packages on this machine, its lock right and the modules of its crates written.
pub(super) fn ready(invocation: &Invocation, project: Project) -> Result<Project, ProjectError> {
    if has_packages(&project.place()?) {
        open(invocation, &project)?.ready()?;
    }
    declare(&project, network(invocation))?;
    Ok(project)
}

/// The lines of what changed in the lock.
pub(super) fn lines(changes: &[Change]) -> String {
    changes.iter().flat_map(|change| [change.to_string(), "\n".to_owned()]).collect()
}
