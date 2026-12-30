//! The slots of the layouts (067 FR-008): each folder `@name` beside a `_layout.tsx` gives the layout a prop with that name,
//! which is the page of the folder that has the address of the request.

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::codes::ROUTE_SLOT;
use crate::covers::{Cover, Kind, around, wrapped};
use crate::entries::{Diagnostic, EntryKind};
use crate::graph::Graph;
use crate::marks::mark;
use crate::pages::Slotted;
use crate::router::{File, Router, StylesOf};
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

/// The marks of the pages among `files` that are in a slot.
pub(crate) fn marks(
    graph: &Graph,
    files: &[File],
    slots: &[Slot],
    places: &BTreeMap<&str, usize>,
) -> BTreeMap<usize, String> {
    let own =
        slots.iter().flat_map(|slot| slot.pages.iter().map(|page| page.file.as_str()).chain(slot.default.as_deref()));
    let modules = own.filter_map(|file| Some(files[*places.get(file)?].module));
    modules.map(|module| (module, mark(graph, module))).collect()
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
    /// The marks of the pages of the slots, by their modules.
    pub marks: &'s BTreeMap<usize, String>,
    pub covers: &'s [Cover],
    pub host: Option<&'s str>,
    /// Its address; none for a path without a route.
    pub pattern: Option<&'s str>,
    pub styles: &'s StylesOf<'s>,
}

impl Slots<'_> {
    /// Adds the files of `around` to `modules`, with those of the pages in the slots of its layouts.
    fn modules(&self, around: &[(usize, &Cover)], modules: &mut Vec<usize>) {
        for (_, cover) in around {
            modules.push(cover.module());
            let is_own = |slot: &&Slot| cover.kind == Kind::Layout && slot.parent == cover.step.folder();
            for slot in self.all.iter().filter(is_own) {
                if let Some((file, _, at)) = self.page(slot) {
                    self.modules(&self.inside(slot, file), modules);
                    modules.push(self.files[at].module);
                }
            }
        }
    }

    /// Writes the last argument of the call for the page of the file `page`, or of an error, inside `around`: its style
    /// sheets, if it has any.
    pub fn write_styles(&self, router: &mut Router, around: &[(usize, &Cover)], page: Option<usize>) {
        let mut modules = Vec::new();
        self.modules(around, &mut modules);
        modules.extend(page.map(|at| self.files[at].module));
        let Some(styles) = (self.styles)(&modules) else { return };
        let known = router.styles.iter().position(|one| *one == styles);
        let place = known.unwrap_or(router.styles.len());
        if known.is_none() {
            router.styles.push(styles);
        }
        let _ = write!(router.text, ", STYLES${place}");
    }

    /// The page of `slot` for the address: its file, its pattern and its place among those of the router.
    fn page<'p>(&'p self, slot: &'p Slot) -> Option<(&'p str, &'p str, usize)> {
        let (file, pattern) = slot.page(self.host, self.pattern)?;
        Some((file, pattern, *self.places.get(file)?))
    }

    /// The covers of `slot` around its page `file`.
    fn inside(&self, slot: &Slot, file: &str) -> Vec<(usize, &Cover)> {
        let folder = slot.folder();
        around(self.covers, file).into_iter().filter(|(_, cover)| cover.step.is_under(&folder)).collect()
    }

    /// Writes the parts of the layout of the folder `parent` for its slots, inside the pages of the errors `statuses`. Gives the
    /// props that the layout takes them with; nothing without slots.
    pub fn write_parts(&self, router: &mut Router, parent: &str, statuses: &[u16]) -> String {
        let mut props = String::new();
        for (place, slot) in self.all.iter().filter(|slot| slot.parent == parent).enumerate() {
            router.text.push_str(if place == 0 { " slots={[" } else { ", " });
            let page = self.page(slot).map(|(.., at)| self.marks[&self.files[at].module].as_str());
            let _ = write!(router.text, "{{ name: {:?}, page: {:?}, content: ", slot.name, page.unwrap_or_default());
            self.write_page(router, slot, statuses);
            router.text.push_str(" }");
            let _ = write!(props, "{}: slots[{place}], ", slot.name);
        }
        router.text.push_str(if props.is_empty() { "" } else { "]}" });
        props
    }

    /// Writes the props of the layout of the folder `parent`, which is in a slot, for its slots.
    pub fn write(&self, router: &mut Router, parent: &str, statuses: &[u16]) {
        for slot in self.all.iter().filter(|slot| slot.parent == parent) {
            router.text.push_str(&slot.name);
            router.text.push_str(": ");
            self.write_page(router, slot, statuses);
            router.text.push_str(", ");
        }
    }

    /// Writes the page of `slot` with what is around it there.
    fn write_page(&self, router: &mut Router, slot: &Slot, statuses: &[u16]) {
        if let Some((file, pattern, at)) = self.page(slot)
            && let Some(page) = &self.files[at].page
        {
            let inside = self.inside(slot, file);
            let page = Slotted { page, at, pattern };
            wrapped(router, &inside, statuses, None, self, &mut |router| page.write(router));
        } else {
            router.text.push_str("null");
        }
    }
}
