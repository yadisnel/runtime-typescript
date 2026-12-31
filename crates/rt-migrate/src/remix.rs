//! The conversion of a project of Remix: each file of `app/routes/`, whose name says its address with dots, goes to its
//! place in the folders of `src/routes/`.

mod places;

use crate::data;
use crate::react;
use crate::react::names::{Alias, Framework, Style};
use crate::{File, Migrated};
use places::Routes;

const REMIX: Framework = Framework { alias: Alias { prefix: "~/", roots: &["app/"] }, style: Style::Remix };

/// The page of the address of a layout that has none in the old project, where it is shown alone.
const ALONE: &str = "import type { JSX } from \"rt:ui\";\n\nexport default function Index(): JSX.Element {\n  \
    return <></>;\n}\n";

/// Converts the TypeScript files of a project of Remix, by their paths from its root.
#[must_use]
pub fn migrate(files: &[File]) -> Migrated {
    data::through(files, Some(&REMIX.alias), routed)
}

/// Converts the pages and the routes of a project.
fn routed(files: &[File]) -> Migrated {
    let routes = Routes::of(files.iter().map(|file| file.path.as_str()));
    let mut migrated = react::migrate(files, |_| &REMIX, |module| routes.placed(module));
    migrated.files.extend(routes.alone().map(|path| File { path, text: ALONE.to_owned() }));
    migrated.files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    migrated
}
