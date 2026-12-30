//! The module that gives the application of a project to its tests (055 FR-005).

use rtc_resolve::entries::EntryKind;
use rtc_resolve::graph::build_with;
use rtc_resolve::provider::SourceProvider;

use crate::disk::Once;
use crate::pool::Threads;
use crate::project::{Project, ProjectError};

/// The text of the module, for a folder from which `back` is the way to that of the project; none when the project has no
/// application.
///
/// # Errors
///
/// When a manifest is wrong, or a route file has nothing to call.
pub fn hosted(
    project: &Project,
    back: &str,
    threads: Threads,
    files: &(dyn SourceProvider + Sync),
) -> Result<Option<String>, ProjectError> {
    let (context, files) = (project.context()?, &Once::new(files));
    let mut roots = project.entries(files, &context);
    // The tests are the ones that use the application.
    roots.entries.retain(|entry| entry.kind != EntryKind::Test);
    let graph = build_with(files, &context, &roots, &threads);
    rtc_resolve::hosted::hosted(&graph, (&roots.routes, &roots.slots), back)
        .map_err(|wrong| ProjectError::Missing(format!("{}: {}", wrong.module, wrong.message)))
}
