//! The conversion of a project of Next.js with the App Router: each page and each route goes to its file of `src/routes/`.

mod places;

use crate::react;
use crate::react::names::{Alias, Directive, Framework, directive};
use crate::{File, Migrated};
use places::placed;

/// The folder of the sources may be the one of the project.
const NEXT: Framework = Framework { alias: Alias { prefix: "@/", roots: &["src/", ""] }, says_client: true };

/// Converts the TypeScript files of a project of Next.js, by their paths from its root.
#[must_use]
pub fn migrate(files: &[File]) -> Migrated {
    react::migrate(files, &NEXT, |module| {
        placed(module.path, matches!(directive(&module.ast), Some((Directive::Server, _))))
    })
}
