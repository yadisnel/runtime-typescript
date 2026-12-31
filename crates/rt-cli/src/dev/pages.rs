//! What an open page has of a build, and what of it changes without loading the page again.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rt_project::assets::{Assets, Style};
use rt_project::hot::Islands;

/// Where something of a page was, and where it is.
pub type Step = (String, String);

/// What the pages of a build have.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pages {
    /// Its style sheets, by the package and the path of each one.
    pub styles: BTreeMap<String, Style>,
    /// Its islands.
    pub islands: Islands,
}

/// What is at another address.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moved {
    /// The style sheets.
    pub styles: Vec<Step>,
    /// The code of the islands.
    pub islands: Vec<Step>,
}

impl Pages {
    /// Those of a build that has `assets`.
    #[must_use]
    pub fn of(assets: Assets) -> Self {
        Self { styles: assets.styles, islands: assets.islands }
    }

    /// Whether the open pages may take a change of the file at `path`: the text of a style sheet is not in the program, and
    /// the code of an island goes to the page apart.
    #[must_use]
    pub fn takes(&self, path: &Path) -> bool {
        let is_sheet = path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("css"));
        is_sheet || self.islands.files.contains(path)
    }

    /// What moved from these pages to those of `after`, when the open ones can take all of it: `changed` has the files that
    /// are not as they were. The names of the classes are in the program and in its pages.
    #[must_use]
    pub fn moved(&self, after: &Self, changed: &[PathBuf]) -> Option<Moved> {
        if !changed.iter().all(|path| after.takes(path)) {
            return None;
        }
        let moved = Moved { styles: self.styles_to(after)?, islands: self.islands_to(after)? };
        (moved != Moved::default()).then_some(moved)
    }

    fn styles_to(&self, after: &Self) -> Option<Vec<Step>> {
        if !self.styles.keys().eq(after.styles.keys()) {
            return None;
        }
        let pairs = || self.styles.values().zip(after.styles.values());
        let is_same = pairs().all(|(old, new)| old.module == new.module);
        is_same.then(|| steps(pairs().map(|(old, new)| (&old.address, &new.address))))
    }

    fn islands_to(&self, after: &Self) -> Option<Vec<Step>> {
        let (old, new) = (&self.islands, &after.islands);
        // The islands that are open run with the runtime of their page.
        if old.runtime != new.runtime || !old.places.keys().eq(new.places.keys()) {
            return None;
        }
        let pairs = || old.places.values().zip(new.places.values());
        let is_same = pairs().all(|(old, new)| old.given == new.given);
        is_same.then(|| steps(pairs().map(|(old, new)| (&old.address, &new.address))))
    }
}

/// The pairs whose addresses are not the same.
fn steps<'a>(pairs: impl Iterator<Item = (&'a String, &'a String)>) -> Vec<Step> {
    pairs.filter(|(old, new)| old != new).map(|(old, new)| (old.clone(), new.clone())).collect()
}

#[cfg(test)]
#[path = "pages_tests.rs"]
mod tests;
