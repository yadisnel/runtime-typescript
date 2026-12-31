//! The conversion of a project of Next.js, with the App Router, with the Pages Router or with both: each page and each
//! route goes to its file of `src/routes/`.

mod pages;
mod places;

use crate::data;
use crate::react;
use crate::react::names::{Alias, Directive, Framework, Style, directive};
use crate::{File, Migrated};
use pages::Pages;
use places::placed;

/// The folder of the sources may be the one of the project.
const ALIAS: Alias = Alias { prefix: "@/", roots: &["src/", ""] };
const NEXT: Framework = Framework { alias: ALIAS, style: Style::App };
const PAGES: Framework = Framework { alias: ALIAS, style: Style::Pages };

/// Converts the TypeScript files of a project of Next.js, by their paths from its root.
#[must_use]
pub fn migrate(files: &[File]) -> Migrated {
    data::through(files, Some(&ALIAS), routed)
}

/// Converts the pages and the routes of a project.
fn routed(files: &[File]) -> Migrated {
    let pages = Pages::of(files.iter().map(|file| file.path.as_str()));
    let framework_of = |path: &str| if pages.is_none() || is_of_app(path) { &NEXT } else { &PAGES };
    let mut migrated = react::migrate(files, framework_of, |module| {
        let is_server = matches!(directive(&module.ast), Some((Directive::Server, _)));
        let own = pages.as_ref().and_then(|pages| pages.placed(module.path));
        own.unwrap_or_else(|| placed(module.path, is_server))
    });
    migrated.files.extend(pages.and_then(Pages::document));
    migrated.files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    migrated
}

/// Whether a file is of the App Router.
fn is_of_app(path: &str) -> bool {
    path.strip_prefix("src/").unwrap_or(path).starts_with("app/")
}
