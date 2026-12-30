//! The slots of the layouts (067 FR-008): each folder `@name` beside a `_layout.tsx` gives the layout a prop with that name,
//! which is the page of the folder that has the address of the request.

use std::collections::BTreeMap;

use crate::codes::ROUTE_SLOT;
use crate::covers::{Cover, around, wrapped};
use crate::entries::{Diagnostic, EntryKind};
use crate::pages::Slotted;
use crate::router::{File, Router};
use crate::routes::{Route, is_same, order};

/// The page of a slot for the addresses without one of their own, and that of the prop `children` of a layout when only a
/// slot has the address.
const DEFAULT_PAGE: &str = "_default.tsx";
const LAYOUT: &str = "_layout.tsx";

/// A folder `@name`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    /// The folder of the layout, from the one of the project and with a `/` at the end.
    pub parent: String,
    /// Its name, which is the one of the prop.
    pub name: String,
    /// Its pages, with the addresses that they are for.
    pub pages: Vec<Route>,
    /// Its `_default.tsx`.
    pub default: Option<String>,
}

impl Slot {
    /// Its folder, with a `/` at the end.
    fn folder(&self) -> String {
        format!("{}@{}/", self.parent, self.name)
    }

    /// Its `_default.tsx`, as a page.
    pub(crate) fn default_page(&self) -> Option<Route> {
        let file = self.default.clone()?;
        Some(Route { pattern: "/".to_owned(), host: None, file, kind: EntryKind::Page })
    }

    /// The file of its page for `pattern`, with the pattern that the file has.
    fn page<'s>(&'s self, host: Option<&str>, pattern: Option<&'s str>) -> Option<(&'s str, &'s str)> {
        let own = pattern.and_then(|pattern| {
            self.pages.iter().find(|page| page.host.as_deref() == host && is_same(&page.pattern, pattern))
        });
        own.map(|page| (page.file.as_str(), page.pattern.as_str()))
            .or_else(|| Some((self.default.as_deref()?, pattern.unwrap_or("/"))))
    }
}

/// The folder and the name of the innermost slot of the file `path`.
pub(crate) fn slot_of(path: &str) -> Option<(&str, &str)> {
    let start = path.rfind("/@")? + 1;
    let (name, _) = path[start + 1..].split_once('/')?;
    Some((&path[..start], name))
}

/// Whether `path` is a `_default.tsx`.
pub(crate) fn is_default(path: &str) -> bool {
    path.rsplit('/').next() == Some(DEFAULT_PAGE)
}

/// Whether a prop may be called `name`.
fn is_name(name: &str) -> bool {
    let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_';
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name.chars().all(is_part)
        && !["children", "ctx"].contains(&name)
}

/// The slots of the pages `found` and of the `_default.tsx` files `defaults`. `layouts` has the files of the layouts. An
/// address that only a slot has becomes one of `routes`, with the `_default.tsx` of the folder of the layout.
pub(crate) fn slots(
    found: Vec<Route>,
    defaults: &[String],
    layouts: &[String],
    routes: &mut Vec<Route>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<Slot> {
    let mut all: BTreeMap<(String, String), (Vec<Route>, Option<String>)> = BTreeMap::new();
    let key = |path: &str| slot_of(path).map(|(parent, name)| (parent.to_owned(), name.to_owned()));
    for page in found {
        if let Some(key) = key(&page.file) {
            all.entry(key).or_default().0.push(page);
        }
    }
    for path in defaults {
        if let Some((parent, name)) = key(path) {
            let is_own = *path == format!("{parent}@{name}/{DEFAULT_PAGE}");
            let own = all.entry((parent, name)).or_default();
            own.1 = if is_own { Some(path.clone()) } else { own.1.take() };
        }
    }
    let mut wrong = |file: &str, message: String| {
        diagnostics.push(Diagnostic { code: ROUTE_SLOT, message, file: file.to_owned() });
    };
    let mut slots = Vec::new();
    for ((parent, name), (mut pages, default)) in all {
        let file = pages.first().map(|page| page.file.clone()).or_else(|| default.clone()).unwrap_or_default();
        if !is_name(&name) {
            wrong(&file, format!("`{name}` cannot be the name of a prop of the layout"));
        }
        if !layouts.contains(&format!("{parent}{LAYOUT}")) {
            wrong(&file, format!("no layout gets the slot `@{name}`: there is no `{parent}{LAYOUT}`"));
        }
        let mut same = Vec::new();
        order(&mut pages, &mut same);
        for Diagnostic { file, message, .. } in same {
            wrong(&file, message);
        }
        let main = format!("{parent}{DEFAULT_PAGE}");
        for page in pages.iter().filter(|_| slot_of(&parent).is_none()) {
            if routes.iter().any(|route| route.host == page.host && is_same(&route.pattern, &page.pattern)) {
                continue;
            }
            if defaults.contains(&main) {
                routes.push(Route { file: main.clone(), ..page.clone() });
            } else {
                let message = format!("no page has the address `{}`: write it, or `{main}`", page.pattern);
                wrong(&page.file, message);
            }
        }
        slots.push(Slot { parent, name, pages, default });
    }
    slots
}

/// The slots of the layouts around a page, for its address.
#[derive(Clone, Copy)]
pub(crate) struct Slots<'s> {
    pub all: &'s [Slot],
    /// The files of the router, and the place of each one.
    pub files: &'s [File],
    pub places: &'s BTreeMap<&'s str, usize>,
    pub covers: &'s [Cover],
    pub host: Option<&'s str>,
    /// Its address; none for a path without a route.
    pub pattern: Option<&'s str>,
}

impl Slots<'_> {
    /// Writes the props of the layout of the folder `parent` for its slots, inside the pages of the errors `statuses`.
    pub fn write(&self, router: &mut Router, parent: &str, statuses: &[u16]) {
        for slot in self.all.iter().filter(|slot| slot.parent == parent) {
            router.text.push_str(&slot.name);
            router.text.push_str(": ");
            let page = slot.page(self.host, self.pattern);
            let page = page.and_then(|(file, pattern)| Some((file, pattern, *self.places.get(file)?)));
            if let Some((file, pattern, at)) = page
                && let Some(page) = &self.files[at].page
            {
                let folder = slot.folder();
                let inside: Vec<_> =
                    around(self.covers, file).into_iter().filter(|(_, cover)| cover.step.is_under(&folder)).collect();
                let page = Slotted { page, at, pattern };
                wrapped(router, &inside, statuses, self, &mut |router| page.write(router));
            } else {
                router.text.push_str("null");
            }
            router.text.push_str(", ");
        }
    }
}
